// SPDX-License-Identifier: GPL-3.0-or-later
//! Locate pwsh without starting a process or looking in the current directory.

use std::os::windows::fs::MetadataExt;
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ,
};

use crate::pcinfo::reg_string;

const APP_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\pwsh.exe";
const VERSIONS: &str = r"Software\Microsoft\PowerShellCore\InstalledVersions";
const ALIAS: &str = r"Microsoft\WindowsApps\Microsoft.PowerShell_8wekyb3d8bbwe\pwsh.exe";

fn candidate(path: &Path) -> bool {
    path.is_absolute()
        && path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("pwsh.exe"))
}

fn available(path: &Path) -> bool {
    if !candidate(path) {
        return false;
    }
    if path.is_file() {
        return true;
    }
    // Store app execution aliases are reparse points. Following one can fail even
    // when the alias is registered. Limit the fallback to the two alias paths.
    (path.ends_with(ALIAS) || path.ends_with(r"Microsoft\WindowsApps\pwsh.exe"))
        && fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir() && m.file_attributes() & 0x400 != 0)
}

fn user_paths(local: &Path) -> [PathBuf; 4] {
    [
        local.join(r"Programs\PowerShell\7\pwsh.exe"),
        local.join(r"Microsoft\PowerShell\7\pwsh.exe"),
        local.join(ALIAS),
        local.join(r"Microsoft\WindowsApps\pwsh.exe"),
    ]
}

fn msi_paths(root: HKEY) -> Vec<PathBuf> {
    let sub = HSTRING::from(VERSIONS);
    let mut key = HKEY::default();
    // SAFETY: sub and the writable handle destination live through the call.
    if unsafe { RegOpenKeyExW(root, &sub, None, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut paths = Vec::new();
    for index in 0.. {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        // SAFETY: key remains open and len gives the buffer capacity in UTF-16 units.
        let result = unsafe {
            RegEnumKeyExW(
                key,
                index,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if result != ERROR_SUCCESS {
            break;
        }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        let version = reg_string(key, &name, "SemanticVersion");
        if version.as_deref().is_some_and(|v| !v.starts_with("7.")) {
            continue;
        }
        if let Some(dir) = reg_string(key, &name, "InstallLocation") {
            paths.push(Path::new(dir.trim_matches('"')).join("pwsh.exe"));
        }
    }
    // SAFETY: this is the handle obtained above, closed exactly once.
    let _ = unsafe { RegCloseKey(key) };
    paths
}

pub fn find() -> Option<PathBuf> {
    let mut paths = Vec::new();
    for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = env::var_os(var) {
            paths.push(PathBuf::from(dir).join(r"PowerShell\7\pwsh.exe"));
        }
    }
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        paths.extend(msi_paths(root));
        if let Some(path) = reg_string(root, APP_PATH, "") {
            paths.push(PathBuf::from(path.trim_matches('"')));
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        paths.extend(user_paths(Path::new(&local)));
    }
    // A launcher test profile can override LOCALAPPDATA without moving Store apps.
    if let Some(local) = reg_string(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders",
        "Local AppData",
    ) {
        paths.extend(user_paths(Path::new(&local)));
    }
    if let Some(home) = env::var_os("USERPROFILE") {
        let home = PathBuf::from(home);
        paths.extend(user_paths(&home.join(r"AppData\Local")));
        paths.push(home.join(r"scoop\apps\pwsh\current\pwsh.exe"));
    }
    if let Some(path) = env::var_os("PATH") {
        paths.extend(
            env::split_paths(&path)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join("pwsh.exe")),
        );
    }
    paths
        .into_iter()
        .find(|p| available(p))
        .or_else(|| portable(&crate::launcher_dir().ok()?.join(PORTABLE)))
}

// PowerShell 7.7.1 x64, self-contained files from Microsoft's signed package.
// LICENSE.txt (MIT) and ThirdPartyNotices.txt are shipped beside pwsh.exe.
// Install only below our own per-user folder, without changing PATH or policy.
const PORTABLE: &str = "PowerShell-7.7.1-win-x64";
const PARTS: [usize; 4] = [41_943_040, 41_943_040, 41_943_040, 3_160_015];
const ARCHIVE_SHA: &str = "d540e4f74293d43ae0b8d533d716af30297adf784bb547a46a739c906daf7207";

fn portable(dir: &Path) -> Option<PathBuf> {
    let exe = dir.join("pwsh.exe");
    if !candidate(&exe)
        || ![
            "pwsh.dll",
            "hostfxr.dll",
            "coreclr.dll",
            "System.Management.Automation.dll",
            "System.Private.CoreLib.dll",
            "pwsh.runtimeconfig.json",
            "pwsh.deps.json",
            "LICENSE.txt",
            "ThirdPartyNotices.txt",
        ]
        .iter()
        .all(|name| dir.join(name).is_file())
        || !crate::providers::file_ok(
            &exe,
            "1d95a10b09d3d2de2afbd95b2094a7de1c4c7196381b73c4a47cb3338109861d",
        )
    {
        return None;
    }
    Some(exe)
}

fn portable_part_url(part: usize) -> String {
    format!("{}/releases/download/launcher-v1.7.2/{PORTABLE}.zip.{part:03}", crate::UPSTREAM_DOWNLOADS)
}

async fn download() -> Result<Vec<u8>, String> {
    let client = crate::project_client()?;
    let mut bytes = Vec::with_capacity(PARTS.iter().sum());
    for (i, size) in PARTS.into_iter().enumerate() {
        let url = portable_part_url(i + 1);
        let mut response = client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| e.to_string())?;
        let end = bytes.len() + size;
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            if bytes.len() + chunk.len() > end {
                return Err("oversized part".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.len() != end {
            return Err("incomplete part".into());
        }
    }
    Ok(bytes)
}

fn install(root: &Path, bytes: Vec<u8>) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    if hex::encode(Sha256::digest(&bytes)) != ARCHIVE_SHA {
        return Err("archive SHA-256 mismatch".into());
    }
    let dir = root.join(PORTABLE);
    if portable(&dir).is_some() {
        return Ok(());
    }
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let work = root.join(format!(
        "{PORTABLE}.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    let stage = work.join("new");
    let previous = work.join("previous");
    let result = (|| {
        archive.extract(&stage).map_err(|e| e.to_string())?;
        portable(&stage).ok_or("incomplete portable runtime")?;
        if portable(&dir).is_some() {
            return Ok(());
        }
        if dir.exists() {
            fs::rename(&dir, &previous).map_err(|e| e.to_string())?;
        }
        if let Err(e) = fs::rename(&stage, &dir) {
            if previous.exists() {
                let _ = fs::rename(&previous, &dir);
            }
            return Err(e.to_string());
        }
        Ok(())
    })();
    if result.is_ok() || !previous.exists() {
        let _ = fs::remove_dir_all(&work);
    }
    result
}

pub async fn ensure() -> Result<(), String> {
    if find().is_some() {
        return Ok(());
    }
    let root = crate::launcher_dir()?;
    let bytes = download()
        .await
        .map_err(|e| format!("PowerShell 7 (GTAHub): {e}"))?;
    tauri::async_runtime::spawn_blocking(move || install(&root, bytes))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("PowerShell 7: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_prerequisite_keeps_its_pinned_upstream_origin() {
        assert_eq!(portable_part_url(1), "https://git.gtahub.st/ByBogdy/victory-bogdy/releases/download/launcher-v1.7.2/PowerShell-7.7.1-win-x64.zip.001");
        assert!(!portable_part_url(1).starts_with(crate::GTAHUB));
    }


    #[test]
    fn only_absolute_pwsh_executables() {
        for name in [
            r"pwsh.exe",
            r".\pwsh.exe",
            r"C:pwsh.exe",
            r"\bin\pwsh.exe",
            r"C:\bin\powershell.exe",
            r"C:\bin\pwsh.exe -File bad.ps1",
        ] {
            assert!(!candidate(Path::new(name)), "{name}");
        }
        assert!(candidate(Path::new(r"D:\Tools\PowerShell 7\PWSH.EXE")));
    }

    #[test]
    fn includes_store_aliases_without_path() {
        let local = Path::new(r"D:\Profile\Local");
        let paths = user_paths(local);
        assert!(paths.contains(&local.join(r"Microsoft\WindowsApps\pwsh.exe")));
        assert!(paths.contains(&local.join(ALIAS)));
        assert!(paths.iter().all(|p| candidate(p)));
        assert!(user_paths(Path::new("relative"))
            .iter()
            .all(|p| !candidate(p)));
    }

    #[test]
    fn rejects_bad_portable_archive_before_touching_disk() {
        let root = env::temp_dir().join(format!("victory-invalid-pwsh-{}", std::process::id()));
        assert!(install(&root, b"wrong".to_vec())
            .unwrap_err()
            .contains("SHA-256"));
        assert!(!root.exists());
    }

    #[test]
    #[ignore = "Checks the release parts in REZ_PWSH_PARTS or downloads the GTAHub package"]
    fn portable_install() {
        let bytes = match env::var_os("REZ_PWSH_PARTS") {
            Some(path) => {
                let mut bytes = Vec::new();
                for (i, size) in PARTS.into_iter().enumerate() {
                    let part =
                        fs::read(Path::new(&path).join(format!("{PORTABLE}.zip.{:03}", i + 1)))
                            .unwrap();
                    assert_eq!(part.len(), size);
                    bytes.extend_from_slice(&part);
                }
                bytes
            }
            None => tauri::async_runtime::block_on(download()).unwrap(),
        };
        let root = env::temp_dir().join(format!("victory-test-pwsh-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = root.join(PORTABLE);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("pwsh.exe"), b"damaged").unwrap();
        assert!(portable(&dir).is_none());
        install(&root, bytes).unwrap();
        let exe = portable(&dir).unwrap();
        let status = std::process::Command::new(exe)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "if ($PSVersionTable.PSVersion.ToString() -ne '7.7.1') {exit 1}",
            ])
            .env("POWERSHELL_UPDATECHECK", "Off")
            .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
            .status()
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(status.success());
    }
}
