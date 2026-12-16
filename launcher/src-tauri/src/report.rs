// SPDX-License-Identifier: GPL-3.0-or-later
//! The report ZIP a player makes to send with a problem: what the game and its start wrote
//! (never dumps of memory, game files or saved games), the settings and the PC's facts, every
//! text through [`crate::perf::sanitize`]. It stays on the PC.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Runs taken (the newest), and how much of each text file's end.
const RUNS: usize = 3;
const MOST_BYTES: u64 = 2 << 20;
/// What a run's log has beside it.
const BESIDE: [&str; 3] = [".stdout.log", ".launch.json", ".exit.json"];
/// Log lines that tell of a crash or a hang.
const CRASH_MARKS: [&str; 8] = ["panicked", "unhandled exception", "exception_", "access violation", "device removed", "DEVICE_HUNG", "DEVICE_REMOVED", "stall: no frame"];
const CRASH_LINES: usize = 80;

pub struct Parts {
    /// The text of the performance report.
    pub summary: String,
    pub pc: String,
    pub config: String,
    /// The runtime's logs (`amd-preload-v1\logs`).
    pub logs_dir: PathBuf,
    /// Single files by the name they get in the ZIP; a missing one is left out.
    pub files: Vec<(String, PathBuf)>,
}

/// The end of a plain file (not a link), at most [`MOST_BYTES`].
fn end_of(path: &Path) -> Option<String> {
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(MOST_BYTES))).ok()?;
    let mut bytes = Vec::new();
    f.take(MOST_BYTES).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // A cut line could hold the end of a path: left out.
    Some(if len > MOST_BYTES { text.split_once('\n').map_or(String::new(), |(_, rest)| rest.to_string()) } else { text })
}

/// The newest runs' logs of `logs` with their companions, newest first.
fn runs(logs: &Path) -> Vec<(String, PathBuf)> {
    let mut all: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(logs)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().into_string().ok()?)))
        .filter(|(_, n)| n.ends_with("-runtime.log"))
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter()
        .take(RUNS)
        .flat_map(|(_, name)| std::iter::once(String::new()).chain(BESIDE.map(str::to_string)).map(move |end| format!("{name}{end}")))
        .map(|name| (format!("logs/{name}"), logs.join(&name)))
        .collect()
}

/// The lines of the runs' logs and exit notes that tell how they ended.
fn crash_info(texts: &[(String, String)]) -> String {
    let mut out = String::new();
    for (name, text) in texts {
        let lines: Vec<&str> = if name.ends_with(".exit.json") {
            text.lines().collect()
        } else {
            let found: Vec<&str> = text.lines().filter(|l| CRASH_MARKS.iter().any(|m| l.contains(m))).collect();
            found[found.len().saturating_sub(CRASH_LINES)..].to_vec()
        };
        if !lines.is_empty() {
            out.push_str(&format!("== {name}\n{}\n", lines.join("\n")));
        }
    }
    if out.is_empty() {
        out.push_str("Nothing about a crash found in the last runs.\n");
    }
    out
}

/// Writes `folder\BY REZ Report <time>.zip`.
pub fn write(folder: &Path, parts: &Parts, secrets: &[String], now: u64) -> Result<PathBuf, String> {
    let mut texts: Vec<(String, String)> = vec![
        ("report.md".into(), parts.summary.clone()),
        ("pc.json".into(), parts.pc.clone()),
        ("launcher-config.json".into(), parts.config.clone()),
    ];
    for (name, path) in runs(&parts.logs_dir).into_iter().chain(parts.files.iter().cloned()) {
        if let Some(text) = end_of(&path) {
            texts.push((name, text));
        }
    }
    texts.push(("crash.txt".into(), crash_info(&texts)));
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = (0..100)
        .map(|n| folder.join(format!("BY REZ Report {now}-{n}.zip")))
        .find(|p| !p.exists())
        .ok_or("too many reports at once")?;
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let done = (|| -> Result<(), String> {
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, text) in &texts {
            zip.start_file(crate::perf::sanitize(name, secrets), options).map_err(|e| e.to_string())?;
            zip.write_all(crate::perf::sanitize(text, secrets).as_bytes()).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(why) = done {
        let _ = std::fs::remove_file(&path);
        return Err(why);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("byrez-report-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(zip: &Path) -> Vec<(String, String)> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
        (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut text = String::new();
                f.read_to_string(&mut text).unwrap();
                (f.name().to_string(), text)
            })
            .collect()
    }

    #[test]
    fn should_hold_the_runs_redacted_and_nothing_else_of_the_folder() {
        let dir = scratch("zip");
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        // "~" is removed at run time: the source holds no text that looks like a real path.
        let log = "start C~:\\Users\\pepe\\game by PEPE-PC mail pepe@~example.org\nERROR thread panicked at host.rs\nTOKEN=abc123\n".replace('~', "");
        std::fs::write(logs.join("20261213-runtime.log"), log).unwrap();
        std::fs::write(logs.join("20261213-runtime.log.exit.json"), "{\"ExitCode\": -1073741819}").unwrap();
        // Not a run's own file: never taken.
        std::fs::write(logs.join("crash.dmp"), "memory").unwrap();
        std::fs::write(logs.join("SARC0001~abc"), "a save").unwrap();
        let parts = Parts {
            summary: "report".into(),
            pc: "{\"gpu\":\"RX 9060 XT\"}".into(),
            config: "{}".into(),
            logs_dir: logs,
            files: vec![("start-errors.txt".into(), dir.join("missing.txt"))],
        };
        let zip = write(&dir.join("out"), &parts, &["PEPE-PC".to_string()], 7).unwrap();
        let entries = read(&zip);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["report.md", "pc.json", "launcher-config.json", "logs/20261213-runtime.log", "logs/20261213-runtime.log.exit.json", "crash.txt"]);
        let all: String = entries.iter().map(|(_, t)| t.as_str()).collect();
        for leak in ["pepe", "PEPE-PC", "example.org", "abc123"] {
            assert!(!all.contains(leak), "{leak}: {all}");
        }
        assert!(all.contains("panicked at host.rs") && all.contains("-1073741819"), "{all}");
        let again = write(&dir.join("out"), &parts, &[], 7).unwrap();
        assert_ne!(zip, again, "an earlier report is never written over");
        let _ = std::fs::remove_dir_all(dir);
    }
}
