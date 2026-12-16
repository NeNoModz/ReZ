// SPDX-License-Identifier: GPL-3.0-or-later
//! Preparation before play for the versions that make their pipelines in the game (beta.23 on).
//!
//! Such a package carries `scripts\PREPARE_AMD.ps1`: it makes, without the game, every shader
//! translation and pipeline the game listed in earlier starts (`<cache>\pipelines\created-pipelines.bin`),
//! so a new program finds them all in its caches at its first start. The launcher runs that script
//! (never the program directly: the script sets the engine's switches, which are part of the caches'
//! keys), follows the program's own progress lines in the console copy the script keeps
//! (`<log>.stdout.log`, `prepare      N / M made`) and, when it ends well, writes a mark with the
//! program's SHA-256 and the mode in the cache folder, so the same program is not prepared twice.
//! Without a pipeline list (no start yet) there is nothing to prepare: the game starts directly.

use crate::{TailPart, TAIL_LINES};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// The marks' file, in the engine's cache folder.
const MARKS: &str = "launcher-prepared.json";

/// The package's prepare script: `scripts\PREPARE_AMD.ps1`, or one beside the program.
pub fn script_of(version_dir: &Path) -> Option<PathBuf> {
    [version_dir.join("scripts").join("PREPARE_AMD.ps1"), version_dir.join("PREPARE_AMD.ps1")].into_iter().find(|p| p.is_file())
}

/// The list of pipelines the game made in earlier starts (what the preparation makes again).
pub fn list_of(cache: &Path) -> PathBuf {
    cache.join("pipelines").join("created-pipelines.bin")
}

pub fn has_list(cache: &Path) -> bool {
    std::fs::metadata(list_of(cache)).is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// Whether a start should prepare first: the package can, there is something to prepare, and this
/// program has not been prepared in this mode yet.
pub fn needed(has_script: bool, has_list: bool, marked: bool) -> bool {
    has_script && has_list && !marked
}

fn marks_of(cache: &Path) -> BTreeMap<String, u64> {
    std::fs::read_to_string(cache.join(MARKS)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn key(sha: &str, mode: &str) -> String {
    format!("{sha}:{mode}")
}

/// When the launcher finished preparing the program with `sha` in `mode` (seconds since 1970).
pub fn prepared_when(cache: &Path, sha: &str, mode: &str) -> Option<u64> {
    marks_of(cache).get(&key(sha, mode)).copied()
}

pub fn mark(cache: &Path, sha: &str, mode: &str, when: u64) -> Result<(), String> {
    let mut marks = marks_of(cache);
    marks.insert(key(sha, mode), when);
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    crate::write_atomic(&cache.join(MARKS), serde_json::to_string_pretty(&marks).map_err(|e| e.to_string())?.as_bytes())
}

/// The SHA-256 of a file, lowercase hex; kept per path, size and time so the Play page's checks
/// do not read the program again each time.
pub fn sha256_of(path: &Path) -> Option<String> {
    use sha2::Digest;
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<(PathBuf, u64, std::time::SystemTime, String)>> = Mutex::new(Vec::new());
    let meta = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file)?;
    let (len, time) = (meta.len(), meta.modified().ok()?);
    if let Some(hit) = SEEN.lock().ok()?.iter().find(|s| s.0 == path && s.1 == len && s.2 == time) {
        return Some(hit.3.clone());
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let sha = hex::encode(hasher.finalize());
    if let Ok(mut seen) = SEEN.lock() {
        seen.retain(|s| s.0 != path);
        seen.push((path.to_path_buf(), len, time, sha.clone()));
    }
    Some(sha)
}

/// The program's progress line: `prepare      N / M made`.
pub fn parse_progress(line: &str) -> Option<(u64, u64)> {
    let rest = line.trim().strip_prefix("prepare")?.trim_start();
    let (done, rest) = rest.split_once(" / ")?;
    let total = rest.trim().strip_suffix("made")?.trim();
    let (done, total): (u64, u64) = (done.trim().parse().ok()?, total.parse().ok()?);
    Some((done.min(total), total))
}

/// V2.2 reports shader translation before replaying the recorded pipeline list.
fn phase_progress(line: &str) -> Option<(&'static str, u64, u64)> {
    if let Some(scan) = line.trim().strip_prefix("containers   scanning for shaders (files scanned: ") {
        let (files, _) = scan.split_once(',')?;
        return Some(("scanning", files.parse().ok()?, 0));
    }
    let (stage, done, total) = if let Some(count) = line.trim().strip_prefix("PROGRESS ") {
        let (done, total) = count.trim().split_once('/')?;
        ("translating", done.trim().parse::<u64>().ok()?, total.trim().parse::<u64>().ok()?)
    } else {
        let (done, total) = parse_progress(line)?;
        ("making", done, total)
    };
    (total > 0 && done <= total).then_some((stage, done, total))
}

#[derive(Default)]
struct PhaseClock {
    origin: Option<(&'static str, u64, u64, std::time::Instant)>,
}

impl PhaseClock {
    fn eta(&mut self, stage: &'static str, done: u64, total: u64, now: std::time::Instant) -> Option<u64> {
        if let Some((phase, first, count, start)) = self.origin {
            if phase == stage && count == total && done >= first {
                return crate::prepare::eta(done - first, total - first, now.duration_since(start).as_secs_f64());
            }
        }
        self.origin = Some((stage, done, total, now));
        None
    }
}

/// The log the script names: `Preparing shaders and pipelines into <cache> (log: <file>)`.
pub fn log_named(line: &str) -> Option<PathBuf> {
    let at = line.rfind("(log: ")?;
    let name = line[at + 6..].trim_end().strip_suffix(')')?.trim();
    (!name.is_empty()).then(|| PathBuf::from(name))
}

/// The arguments of the prepare script: the program, the logs' folder and the start's comparison
/// set when the script takes it (the set's switches are part of the caches' keys).
pub fn script_args(script: &Path, exe: &Path, logs: &Path, mode: &str, script_text: &str) -> Vec<String> {
    let mut args = vec![
        "-NoProfile".to_string(),
        "-ExecutionPolicy".into(),
        "RemoteSigned".into(),
        "-File".into(),
        script.display().to_string(),
        "-Executable".into(),
        exe.display().to_string(),
        "-LogDirectory".into(),
        logs.display().to_string(),
    ];
    if mode != "normal" && script_text.contains(&format!("'{mode}'")) {
        args.extend(["-Experiment".to_string(), mode.to_string()]);
    }
    args
}

/// A preparation that failed: why, and the end of what it wrote.
#[derive(Serialize, Clone, Debug)]
pub struct Failure {
    pub tag: String,
    pub why: String,
    pub parts: Vec<TailPart>,
}

/// Reads what was appended to a file since `at` (whole lines only).
fn new_lines(path: &Path, at: &mut u64) -> Vec<String> {
    let Ok(mut f) = std::fs::File::open(path) else { return Vec::new() };
    if f.seek(SeekFrom::Start(*at)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if f.take(4 << 20).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let Some(end) = bytes.iter().rposition(|&b| b == b'\n') else { return Vec::new() };
    *at += end as u64 + 1;
    String::from_utf8_lossy(&bytes[..end]).lines().map(|l| l.trim_end().to_string()).collect()
}

/// Runs the package's prepare script; `emit` gets its progress (the stages of
/// [`crate::prepare::Progress`]: "start", "making", "done"). Blocking: call it off the UI thread.
/// `Err`: [`crate::prepare::CANCELLED`], or the failure with the end of the logs.
pub fn run(tag: &str, version_dir: &Path, mode: &str, logs: &Path, env: &[(String, String)], emit: &dyn Fn(crate::prepare::Progress)) -> Result<(), Failure> {
    let fail = |why: String, parts: Vec<TailPart>| Failure { tag: tag.into(), why, parts };
    let exe = version_dir.join("rez-engine.exe");
    let script = script_of(version_dir).ok_or_else(|| fail("this version has no preparation script".into(), Vec::new()))?;
    if !exe.is_file() {
        return Err(fail("this version is not installed".into(), Vec::new()));
    }
    if crate::prepare::game_running() {
        return Err(fail("close the game before preparing".into(), Vec::new()));
    }
    run_script(tag, version_dir, &script, &exe, mode, logs, env, emit)
}

/// [`run`] once the game is known not to be running.
fn run_script(tag: &str, version_dir: &Path, script: &Path, exe: &Path, mode: &str, logs: &Path, env: &[(String, String)], emit: &dyn Fn(crate::prepare::Progress)) -> Result<(), Failure> {
    use crate::prepare::{Progress, CANCELLED};
    #[cfg(launcher_windows)]
    use std::os::windows::process::CommandExt;
    #[cfg(launcher_windows)]
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let fail = |why: String, parts: Vec<TailPart>| Failure { tag: tag.into(), why, parts };
    let _running = crate::prepare::Running::start();
    let shell = crate::pwsh().ok_or_else(|| fail(crate::RUNNER_MISSING.into(), Vec::new()))?;
    let text = std::fs::read_to_string(script).unwrap_or_default();
    std::fs::create_dir_all(logs).map_err(|e| fail(e.to_string(), Vec::new()))?;
    #[cfg(launcher_windows)]
    let mut cmd = {
        let mut cmd = std::process::Command::new(shell);
        // The same engine environment PLAY sets (launcher switches, frame generator, memory).
        cmd.envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let private = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("ReZ"));
        let own_cache = private.map_or_else(Vec::new, |p| crate::cachesize::cache_args(&p, &text));
        cmd.args(script_args(script, exe, logs, mode, &text))
            .args(own_cache)
            .current_dir(version_dir)
            .env("NoDefaultCurrentDirectoryInExePath", "1")
            .stdin(std::process::Stdio::null());
        cmd
    };
    // Linux: the package's linux/play.sh --prepare, with the same engine environment.
    #[cfg(not(launcher_windows))]
    let mut cmd = {
        let play = crate::platform::play_script(version_dir).ok_or_else(|| fail("this version has no Linux start (linux/play.sh): use a V2.4 package or newer".into(), Vec::new()))?;
        // The comparison set and the program's path are the Windows script's arguments; play.sh has its own.
        let _ = (exe, mode, &text);
        let config = crate::read_config();
        let private = crate::private_dir().map_err(|e| fail(e, Vec::new()))?;
        let mut cmd = crate::linux::start_command(shell, &play, version_dir, &config.game_dir, None, true, false, &private, logs, crate::proton_pick(&config).as_ref().map(|p| p.path.as_path()));
        cmd.envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        cmd
    };
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(launcher_windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    emit(Progress { tag: tag.into(), stage: "start", done: 0, total: 0, eta_s: None });
    let mut child = cmd.spawn().map_err(|e| fail(e.to_string(), Vec::new()))?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let mut readers = Vec::new();
    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)].into_iter().flatten() {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || {
            let mut from = BufReader::new(pipe);
            let mut line = Vec::new();
            while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                let _ = tx.send(String::from_utf8_lossy(&line).trim_end().to_string());
                line.clear();
            }
        }));
    }
    drop(tx);
    let mut said: Vec<String> = Vec::new();
    let mut log: Option<PathBuf> = None;
    let mut console_at = 0u64;
    let mut clock = PhaseClock::default();
    let mut cancelled = false;
    let status = loop {
        if !cancelled && crate::prepare::CANCEL.load(Ordering::Relaxed) {
            cancelled = true;
            crate::prepare::end_tree(&mut child);
        }
        while let Ok(line) = rx.try_recv() {
            if log.is_none() {
                log = log_named(&line);
            }
            said.push(line);
        }
        if let Some(log) = &log {
            let mut console = log.clone().into_os_string();
            console.push(".stdout.log");
            // Keep the latest count for each phase in this 300 ms poll.
            let mut updates: Vec<(&str, u64, u64)> = Vec::new();
            for line in new_lines(Path::new(&console), &mut console_at) {
                let Some(next) = phase_progress(&line) else { continue };
                if updates.last().is_some_and(|prev| prev.0 == next.0) {
                    updates.pop();
                }
                updates.push(next);
            }
            for (stage, done, total) in updates {
                let eta_s = if total == 0 { None } else { clock.eta(stage, done, total, std::time::Instant::now()) };
                emit(Progress { tag: tag.into(), stage, done, total, eta_s });
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(300)),
            Err(_) => break None,
        }
    };
    for r in readers {
        let _ = r.join();
    }
    said.extend(rx.try_iter());
    if cancelled {
        return Err(fail(CANCELLED.into(), Vec::new()));
    }
    let code = status.and_then(|s| s.code());
    if code == Some(0) {
        emit(Progress { tag: tag.into(), stage: "done", done: 1, total: 1, eta_s: Some(0) });
        return Ok(());
    }
    // What the script said (its error when it stopped itself), the program's log and its console copy.
    let mut parts = vec![TailPart { source: "script", lines: crate::tail_lines(&said.join("\n"), TAIL_LINES) }];
    if let Some(log) = log.or_else(|| said.iter().find_map(|l| log_named(l))) {
        let mut console = log.clone().into_os_string();
        console.push(".stdout.log");
        parts.push(TailPart { source: "log", lines: crate::file_tail(&log) });
        parts.push(TailPart { source: "console", lines: crate::file_tail(Path::new(&console)) });
    }
    parts.retain(|p| !p.lines.is_empty());
    Err(fail(crate::prepare::reason(code), parts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v22_reports_two_distinct_totals() {
        assert_eq!(phase_progress("containers   scanning for shaders (files scanned: 82, unique shaders: 25933, processed: 1530)"), Some(("scanning", 82, 0)));
        assert_eq!(phase_progress("PROGRESS 6400/25985\r"), Some(("translating", 6400, 25985)));
        assert_eq!(phase_progress("PROGRESS 25985/25985"), Some(("translating", 25985, 25985)));
        assert_eq!(phase_progress("prepare      703 / 107853 made"), Some(("making", 703, 107853)));
        for bad in ["PROGRESS 0/0", "PROGRESS 7/5", "PROGRESS 1/", "PROGRESS 4/5 extra", "log PROGRESS 1/5"] {
            assert_eq!(phase_progress(bad), None);
        }
    }

    #[test]
    fn v22_estimates_only_work_seen_in_the_current_phase() {
        let mut clock = PhaseClock::default();
        let at = std::time::Instant::now();
        let later = at + std::time::Duration::from_secs(10);
        assert_eq!(clock.eta("translating", 50, 100, at), None);
        assert_eq!(clock.eta("translating", 60, 100, later), Some(40));
        assert_eq!(clock.eta("making", 5, 200, later), None);
        let end = later + std::time::Duration::from_secs(2);
        assert_eq!(clock.eta("making", 10, 200, end), Some(76));
        assert_eq!(clock.eta("making", 10, 300, end), None);
    }

    const PREPARE: &str = include_str!("testdata/prepare_amd_beta23.ps1");

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-launcher-engineprep-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn should_read_the_programs_progress_lines_when_it_prepares() {
        assert_eq!(parse_progress("prepare      120 / 4794 made"), Some((120, 4794)));
        assert_eq!(parse_progress("prepare      4794 / 4794 made\r"), Some((4794, 4794)));
        assert_eq!(parse_progress("prepare      9 / 3 made"), Some((3, 3)));
        assert_eq!(parse_progress("prepared     4794 listed, 4794 pipelines queued in 80 s: 4794 compiled"), None);
        assert_eq!(parse_progress("2026-12-05T21:00:00Z  INFO rez_gpu::host: prepare 1 / 2 made"), None);
        assert_eq!(parse_progress("prepare      x / 2 made"), None);
    }

    #[test]
    fn should_find_the_log_the_script_names_when_it_starts() {
        let line = r"Preparing shaders and pipelines into C:\Profiles\p\AppData\Local\ReZ\rez-cache (log: C:\Profiles\p\AppData\Local\ReZ\amd-preload-v1\logs\20261205-210000-prepare.log)";
        assert_eq!(log_named(line), Some(PathBuf::from(r"C:\Profiles\p\AppData\Local\ReZ\amd-preload-v1\logs\20261205-210000-prepare.log")));
        assert_eq!(log_named("exit 0"), None);
        // The package's script says it in those words.
        assert!(PREPARE.contains("Write-Host \"Preparing shaders and pipelines into $CacheDirectory (log: $log)\""));
        assert!(PREPARE.contains("-RedirectStandardOutput ($log + '.stdout.log')"));
    }

    #[test]
    fn should_pass_only_parameters_the_prepare_script_takes() {
        let (script, exe, logs) = (Path::new(r"D:\v\scripts\PREPARE_AMD.ps1"), Path::new(r"D:\v\rez-engine.exe"), Path::new(r"D:\l"));
        let normal = script_args(script, exe, logs, "normal", PREPARE);
        assert_eq!(normal[4..], [r"D:\v\scripts\PREPARE_AMD.ps1", "-Executable", r"D:\v\rez-engine.exe", "-LogDirectory", r"D:\l"]);
        for p in ["$Executable", "$LogDirectory", "$Experiment"] {
            assert!(PREPARE.contains(p), "{p}");
        }
        assert_eq!(script_args(script, exe, logs, "wave64", PREPARE)[9..], ["-Experiment", "wave64"]);
        // A set the script does not name is not handed on.
        assert_eq!(script_args(script, exe, logs, "rt-lite", PREPARE).len(), 9);
        // The list it needs is the one the launcher checks.
        assert!(PREPARE.contains(r"'pipelines\created-pipelines.bin'"));
        assert!(PREPARE.contains("'rez-cache'"));
    }

    #[test]
    fn should_prepare_only_when_there_is_a_script_a_list_and_no_mark_for_this_program() {
        assert!(needed(true, true, false));
        assert!(!needed(true, false, false), "no list yet: the game starts directly");
        assert!(!needed(false, true, false), "a package without the script");
        assert!(!needed(true, true, true), "this program was prepared already");
    }

    #[test]
    fn should_keep_a_mark_per_program_and_mode_when_a_preparation_ends_well() {
        let cache = scratch("marks");
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        assert_eq!(prepared_when(&cache, &a, "normal"), None);
        mark(&cache, &a, "normal", 7).unwrap();
        mark(&cache, &a, "wave64", 8).unwrap();
        assert_eq!(prepared_when(&cache, &a, "normal"), Some(7));
        assert_eq!(prepared_when(&cache, &a, "wave64"), Some(8));
        assert_eq!(prepared_when(&cache, &b, "normal"), None, "a new program is prepared again");
        assert!(!has_list(&cache));
        std::fs::create_dir_all(cache.join("pipelines")).unwrap();
        std::fs::write(list_of(&cache), []).unwrap();
        assert!(!has_list(&cache), "an empty list holds nothing to prepare");
        std::fs::write(list_of(&cache), [1u8; 4]).unwrap();
        assert!(has_list(&cache));
        let _ = std::fs::remove_dir_all(cache);
    }

    #[test]
    fn should_find_the_prepare_script_in_scripts_or_beside_the_program() {
        let dir = scratch("script");
        assert_eq!(script_of(&dir), None);
        std::fs::write(dir.join("PREPARE_AMD.ps1"), "x").unwrap();
        assert_eq!(script_of(&dir), Some(dir.join("PREPARE_AMD.ps1")));
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts").join("PREPARE_AMD.ps1"), "x").unwrap();
        assert_eq!(script_of(&dir), Some(dir.join("scripts").join("PREPARE_AMD.ps1")));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The whole run with a stand-in prepare script (PowerShell 7 needed; skipped without it).
    #[test]
    fn should_follow_the_progress_and_keep_the_logs_end_when_the_script_runs() {
        if crate::pwsh().is_none() {
            return;
        }
        let dir = scratch("run");
        let logs = dir.join("logs");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("rez-engine.exe"), b"stand-in").unwrap();
        // As the package's script: names its log, the program's console copy gets the progress lines.
        let script = r#"param([string]$Executable, [string]$LogDirectory, [ValidateSet('none','wave64')][string]$Experiment = 'none')
$log = Join-Path $LogDirectory 'x-prepare.log'
Write-Host "Preparing shaders and pipelines into C:\cache (log: $log)"
Set-Content -LiteralPath ($log + '.stdout.log') -Value @('prepare      1 / 4 made', 'prepare      4 / 4 made')
Set-Content -LiteralPath $log -Value @('ERROR rez_gpu: driver lost', "experiment $Experiment")
if ($env:STAND_IN_FAIL -eq '1') { exit 3 }
exit 0
"#;
        std::fs::write(dir.join("scripts").join("PREPARE_AMD.ps1"), script).unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        let emit = |p: crate::prepare::Progress| seen.lock().unwrap().push((p.stage, p.done, p.total));
        std::env::remove_var("STAND_IN_FAIL");
        let (script, exe) = (dir.join("scripts").join("PREPARE_AMD.ps1"), dir.join("rez-engine.exe"));
        if let Err(f) = run_script("t", &dir, &script, &exe, "normal", &logs, &[], &emit) {
            panic!("{f:?}");
        }
        let stages = seen.lock().unwrap().clone();
        assert_eq!(stages.first(), Some(&("start", 0, 0)));
        assert!(stages.contains(&("making", 4, 4)), "{stages:?}");
        assert_eq!(stages.last(), Some(&("done", 1, 1)));
        std::env::set_var("STAND_IN_FAIL", "1");
        let failed = run_script("t", &dir, &script, &exe, "wave64", &logs, &[], &|_| {}).unwrap_err();
        std::env::remove_var("STAND_IN_FAIL");
        assert!(failed.why.contains("code 3"), "{}", failed.why);
        let log = failed.parts.iter().find(|p| p.source == "log").expect("the log's end");
        assert_eq!(log.lines, ["ERROR rez_gpu: driver lost", "experiment wave64"]);
        assert!(failed.parts.iter().any(|p| p.source == "console" && p.lines.len() == 2));
        assert!(!crate::prepare::running());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn should_hash_a_file_and_read_new_whole_lines_only() {
        let dir = scratch("hash");
        let f = dir.join("x.bin");
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(sha256_of(&f).as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        assert_eq!(sha256_of(&f).as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        assert_eq!(sha256_of(&dir.join("none")), None);
        let log = dir.join("c.log");
        std::fs::write(&log, "prepare      1 / 2 made\nprepare      2 / ").unwrap();
        let mut at = 0;
        assert_eq!(new_lines(&log, &mut at), ["prepare      1 / 2 made"]);
        assert_eq!(new_lines(&log, &mut at), Vec::<String>::new());
        std::fs::write(&log, "prepare      1 / 2 made\nprepare      2 / 2 made\n").unwrap();
        assert_eq!(new_lines(&log, &mut at), ["prepare      2 / 2 made"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
// A direct engine run has no GUI receipt. Check the on-disk inventory only.
// The engine still validates identity, hashes and driver compatibility at PLAY.
fn imported_inventory(cache: &Path) -> Option<bool> {
    let blobs = cache.join("pipelines/blobs");
    let file = std::fs::File::open(blobs.join("warm-manifest-v1.bin")).ok()?;
    let len = file.metadata().ok()?.len();
    if !(72..=128 * 1024 * 1024).contains(&len) || (len - 40) % 32 != 0 {
        return None;
    }
    let mut reader = BufReader::new(file);
    let mut header = [0; 40];
    reader.read_exact(&mut header).ok()?;
    if &header[..8] != b"VICMAN01" { return None; }
    let mut names = std::collections::HashSet::new();
    for _ in 0..(len - 40) / 32 {
        let mut record = [0; 32];
        reader.read_exact(&mut record).ok()?;
        names.insert(<[u8; 16]>::try_from(&record[16..]).ok()?);
    }
    let mut shader = false;
    'shards: for shard in std::fs::read_dir(cache.join("shaders")).ok()?.flatten() {
        let Ok(entries) = std::fs::read_dir(shard.path()) else { continue };
        for entry in entries.flatten() {
            if entry.file_name().len() != 62 { continue; }
            let mut magic = [0; 4];
            if std::fs::File::open(entry.path()).and_then(|mut f| f.read_exact(&mut magic)).is_ok() && &magic == b"VSH1" {
                shader = true;
                break 'shards;
            }
        }
    }
    if !shader { return None; }
    for i in 0..256 {
        let prefix = format!("{i:02x}");
        let Ok(entries) = std::fs::read_dir(blobs.join(&prefix)) else { continue };
        for entry in entries.flatten() {
            let mut name = [0; 16];
            name[0] = i as u8;
            if hex::decode_to_slice(entry.file_name().to_string_lossy().as_bytes(), &mut name[1..]).is_ok()
                && entry.metadata().is_ok_and(|m| m.is_file() && m.len() > 32) {
                names.remove(&name);
            }
        }
    }
    Some(names.is_empty())
}

pub fn imported(cache: &Path) -> bool {
    if cache.join(MARKS).exists() || !has_list(cache) || !cache.join("shaders").is_dir() { return false; }
    let path = cache.join("pipelines/blobs/warm-manifest-v1.bin");
    let Ok(time) = path.metadata().and_then(|m| m.modified()) else { return false };
    // Several UI queries and the launch guard share one directory walk.
    static LAST: std::sync::Mutex<Option<(PathBuf, std::time::SystemTime, std::time::Instant, bool)>> = std::sync::Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return false };
    if let Some((p, t, checked, result)) = last.as_ref() {
        if *p == path && *t == time && checked.elapsed().as_secs() < 60 { return *result; }
    }
    let result = imported_inventory(cache) == Some(true);
    *last = Some((path, time, std::time::Instant::now(), result));
    result
}

#[test]
fn direct_cache_inventory() {
    let root = std::env::temp_dir().join(format!("v22-import-{}", std::process::id()));
    let blobs = root.join("pipelines/blobs");
    std::fs::create_dir_all(blobs.join("01")).unwrap();
    std::fs::create_dir_all(root.join("shaders/02")).unwrap();
    std::fs::write(list_of(&root), b"list").unwrap();
    let manifest = blobs.join("warm-manifest-v1.bin");
    let mut data = b"VICMAN01".to_vec();
    data.resize(56, 0);
    data.extend([1; 16]);
    std::fs::write(&manifest, &data).unwrap();
    assert_ne!(imported_inventory(&root), Some(true));
    std::fs::write(root.join("shaders/02").join("ab".repeat(31)), b"VSH1data").unwrap();
    assert_eq!(imported_inventory(&root), Some(false));
    std::fs::write(blobs.join("01").join("01".repeat(15)), [1; 64]).unwrap();
    assert!(imported(&root));
    assert!(!root.join(MARKS).exists());
    mark(&root, "other", "mode", 1).unwrap();
    assert!(!imported(&root));
    data.pop();
    std::fs::write(manifest, data).unwrap();
    assert_ne!(imported_inventory(&root), Some(true));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore]
fn verify_local_inventory() {
    let cache = PathBuf::from(std::env::var_os("REZ_TEST_CACHE").unwrap());
    assert!(imported(&cache));
}
