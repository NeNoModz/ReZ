// SPDX-License-Identifier: GPL-3.0-or-later
//! Linux support (experimental): the parts that touch the system - which Proton is installed, the
//! `play.sh` command, whether the game runs, ending a preparation. The text and path logic they
//! use is in `platform.rs` (tested on every system). Structure after the Linux layer of the
//! launcher's upstream, skuza-oss/vodka v0.7.3 (GPL-3.0): see NOTICE.md.
#![allow(dead_code)] // used by the Linux build only; Windows compiles it for its checks and tests

use crate::platform::{self, Lookup, ProtonPick};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn is_proton(dir: &Path) -> bool {
    dir.join("proton").is_file()
}

fn pick_of(path: PathBuf) -> ProtonPick {
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    ProtonPick { path, name, old: false }
}

/// The Proton a start will use: the player's choice (`chosen`, a folder with `proton` in it), else
/// `PROTONPATH`, else what `linux/play.sh` would find ([`platform::choose_proton`]).
pub fn find_proton(env: Lookup, chosen: &str) -> Option<ProtonPick> {
    let fixed = |p: &str| Some(PathBuf::from(p)).filter(|p| p.is_absolute() && is_proton(p)).map(pick_of);
    if !chosen.is_empty() {
        return fixed(chosen);
    }
    if let Some(p) = env("PROTONPATH").filter(|p| !p.is_empty()) {
        return fixed(&p);
    }
    let mut ge: Vec<PathBuf> = Vec::new();
    let mut experimental: Option<PathBuf> = None;
    for root in platform::steam_roots(env) {
        if let Ok(entries) = std::fs::read_dir(root.join("compatibilitytools.d")) {
            ge.extend(entries.flatten().map(|e| e.path()).filter(|p| is_proton(p) && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("GE-Proton"))));
        }
        let exp = root.join("steamapps").join("common").join("Proton - Experimental");
        if experimental.is_none() && is_proton(&exp) {
            experimental = Some(exp);
        }
    }
    platform::choose_proton(&ge, experimental.as_deref())
}

/// What a `bash linux/play.sh` start of `version_dir` runs with: the folders the launcher keeps
/// (so its logs, caches and saves are where it looks), the chosen Proton, and the engine's own
/// environment. The mode ([`platform::play_args`]) is `--prepare` for the preparation.
#[allow(clippy::too_many_arguments)]
pub fn start_command(
    shell: PathBuf,
    script: &Path,
    version_dir: &Path,
    game: &str,
    console: Option<&str>,
    prepare: bool,
    intro: bool,
    private: &Path,
    logs: &Path,
    proton: Option<&Path>,
) -> Command {
    let mut cmd = Command::new(shell);
    cmd.args(platform::play_args(script, game, console, prepare, intro))
        .current_dir(version_dir)
        .envs(platform::play_env(private, logs, proton))
        // Nobody is at a terminal: the script must not ask for the game folder.
        .stdin(Stdio::null());
    detach(&mut cmd);
    cmd
}

/// Its own process group, so the whole start (script, umu-run, Proton) can be ended at once.
fn detach(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(not(unix))]
    let _ = cmd;
}

/// The `-Console` value the shared start code put among the PowerShell arguments.
pub fn console_of(args: &[String]) -> Option<&str> {
    args.windows(2).find(|w| w[0] == "-Console").map(|w| w[1].as_str())
}

/// Whether a process whose command line matches `pattern` (an extended regular expression) runs.
pub fn running(pattern: &str) -> bool {
    Command::new("pgrep").args(["-f", pattern]).stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| o.status.success())
}

/// Ends a start: its process group, then the engine's own processes (Proton keeps them
/// outside the group), then the child itself.
pub fn end_tree(child: &mut std::process::Child) {
    let quiet = |name: &str, args: &[&str]| {
        let _ = Command::new(name).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    };
    quiet("kill", &["-TERM", "--", &format!("-{}", child.id())]);
    quiet("pkill", &["-TERM", "-f", r"rez-engine\.exe"]);
    let _ = child.kill();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-linux-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn make(dir: &Path, rel: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"#!/bin/sh\n").unwrap();
    }

    #[test]
    fn should_find_proton_in_the_steam_folders() {
        let home = tree();
        let steam = home.join(".local").join("share").join("Steam");
        make(&steam, "compatibilitytools.d/GE-Proton10-30/proton");
        make(&steam, "compatibilitytools.d/GE-Proton11-18/proton");
        make(&steam, "compatibilitytools.d/GE-Proton11-99/readme.txt"); // no proton file: not one
        make(&steam, "steamapps/common/Proton - Experimental/proton");
        let home_s = home.display().to_string().replace('\\', "/");
        let env = move |k: &str| (k == "HOME").then(|| home_s.clone());
        if cfg!(unix) {
            let p = find_proton(&env, "").unwrap();
            assert_eq!(p.name, "GE-Proton11-18");
            assert!(!p.old);
        }
        // The player's own choice wins, and must have a proton file.
        let own = steam.join("steamapps").join("common").join("Proton - Experimental");
        if cfg!(unix) {
            assert_eq!(find_proton(&env, &own.display().to_string()).unwrap().name, "Proton - Experimental");
        }
        assert_eq!(find_proton(&env, &steam.display().to_string()), None);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn should_take_the_console_from_the_start_arguments() {
        let a: Vec<String> = ["-File", "x", "-Console", "series-s"].iter().map(ToString::to_string).collect();
        assert_eq!(console_of(&a), Some("series-s"));
        assert_eq!(console_of(&a[..2]), None);
    }

    #[test]
    fn should_build_the_play_sh_command() {
        let c = start_command(
            PathBuf::from("/usr/bin/bash"),
            Path::new("/v/linux/play.sh"),
            Path::new("/v"),
            "/games/g",
            Some("series-x"),
            true,
            false,
            Path::new("/d/ReZ"),
            Path::new("/d/ReZ/amd-preload-v1/logs"),
            None,
        );
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["/v/linux/play.sh", "--prepare", "--console", "series-x", "/games/g"]);
        assert_eq!(c.get_program().to_string_lossy(), "/usr/bin/bash");
        let envs: Vec<String> = c.get_envs().filter_map(|(k, _)| k.to_str().map(String::from)).collect();
        assert!(envs.iter().any(|k| k == "REZ_LINUX_DATA") && envs.iter().any(|k| k == "REZ_LINUX_LOGS"));
    }
}
