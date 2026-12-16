// SPDX-License-Identifier: GPL-3.0-or-later
//! Restore V2.4.0 dependencies from the pinned GTAHub release.
//! Microsoft prerequisites retain their own signature and digest checks.
//! - Microsoft's Direct3D 12 runtime (Agility SDK 1.614.1) for Windows 10,
//!   whose own stops below shader model 6.6: from Microsoft's NuGet package,
//!   package and file checked against pinned SHA-256 values, and put in the
//!   version's own `D3D12` folder. Windows' own files are never touched.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const FSR_FILES: [&str; 3] = ["amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll"];

const D3D12_URL: &str = "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.614.1";
const D3D12_PACKAGE: &str = "9880aa91602dd51dd6cf7911a2bca7a2323513b15338573cde014b3356eeaff2";
const D3D12_ENTRY: &str = "build/native/bin/x64/D3D12Core.dll";
const D3D12_FILE: &str = "8a23d826b25b4329522ff451cb52b7f2b34d7f2913cfeb878371ce8bd765fe2d";

/// Pictures of the F1 menu that use AMD FSR, the only ones with frame generation.
pub fn picture_has_fsr(picture: &str) -> bool {
    matches!(picture, "series-s-fsr" | "1080p-fsr")
}

/// Where the release's script looks for AMD's SDK.
pub fn fsr_dir(local: &Path) -> PathBuf {
    local.join("ReZ").join("providers").join("fidelityfx-v2.4.0")
}

/// Whether a library of AMD's SDK is not there.
pub fn fsr_missing(dir: &Path) -> bool {
    FSR_FILES.iter().any(|f| !std::fs::metadata(dir.join(f)).is_ok_and(|m| m.is_file() && m.len() > 0))
}

/// What to say of the picture and frame generation before a start: "fsr"
/// (AMD's SDK is missing), "fgpic" (2X asked for with a picture without FSR).
pub fn picture_warnings(picture: &str, framegen: &str, sdk_missing: bool) -> Vec<&'static str> {
    match (picture_has_fsr(picture), framegen == "2") {
        (true, _) if sdk_missing => vec!["fsr"],
        (false, true) => vec!["fgpic"],
        _ => Vec::new(),
    }
}

/// Whether the start needs Microsoft's newer Direct3D 12: Windows 10 with a
/// shader model known to be below 6.6, and no runtime beside the program.
pub fn needs_d3d12(build: Option<u32>, model_66: Option<bool>, version: &Path) -> bool {
    build.is_some_and(|b| b < 22000) && model_66 == Some(false) && !version.join("D3D12").join("D3D12Core.dll").is_file()
}

const REINSTALL: &str = "Reinstall V2.4.0 from GTAHub to restore missing files";

/// The GTAHub package includes FSR. Do not execute legacy SDK download scripts.
pub fn install_fsr(_shell: &Path, _script: &Path) -> Result<(), String> {
    Err(format!("AMD FSR: {REINSTALL}"))
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}


const V20_FSR_HASHES: [&str; 3] = [
    "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
    "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
    "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
];
const V20_D3D12_URL: &str = "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.620.2";
const V20_D3D12_PACKAGE: &str = "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc";
const V20_D3D12_FILE: &str = "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0";

fn file_present(path: &Path) -> bool {
    path.metadata().is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}

/// The published versions whose ZIP left AMD's FSR and Microsoft's D3D12Core out: the
/// launcher fetches the exact files those versions were tested with (pinned SHA-256).
/// V2.0.0, and from V2.2.0 on (its own runtime set, [`install_v22_runtime`]); V2.1 ships them.
pub fn runtime_repair_for(tag: &str) -> bool {
    tag == "v2.0.0" || is_v22_or_later(tag)
}

/// `vMAJOR.MINOR.PATCH[-suffix]` at or past 2.2.0. A suffix (test, rc) counts as its version:
/// a V2.2 test package needs the same files as V2.2.
pub fn is_v22_or_later(tag: &str) -> bool {
    at_least(tag, (2, 2, 0))
}

/// The same for 2.4.0 (test and rc tags count as their version).
pub fn is_v24_or_later(tag: &str) -> bool {
    at_least(tag, (2, 4, 0))
}

fn at_least(tag: &str, min: (u64, u64, u64)) -> bool {
    let core = tag.strip_prefix('v').unwrap_or(tag);
    let core = core.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<u64> = match core.split('.').map(str::parse).collect::<Result<_, _>>() {
        Ok(parts) => parts,
        Err(_) => return false,
    };
    parts.len() == 3 && (parts[0], parts[1], parts[2]) >= min
}

/// Whether the launcher should fetch the runtime of `tag` before a start, for the card
/// `vendor` ("AMD" or "NVIDIA") chosen on the Play page.
pub fn runtime_repair_needed(tag: &str, version: &Path, vendor: &str) -> bool {
    if tag == crate::ENGINE {
        return vc_runtime_missing(version) || !missing_base(version).is_empty()
            || (vendor == "NVIDIA" && !nv_ready(version));
    }
    if is_v22_or_later(tag) {
        v22_runtime_missing(version, vendor)
    } else {
        runtime_repair_for(tag) && v20_runtime_missing(version)
    }
}

/// Fetches what `tag` lacks for `vendor` (see [`runtime_repair_for`]).
pub async fn install_runtime(client: &reqwest::Client, tag: &str, version: &Path, vendor: &str) -> Result<(), String> {
    if tag == crate::ENGINE {
        install_vc_runtime(client, version).await?;
        repair_base(version).await?;
        // DLSS is optional: without it the game scales with FSR, so a failed download never blocks PLAY.
        if vendor == "NVIDIA" && !nv_ready(version) {
            let _ = crate::nvidia::repair(version).await;
        }
        return Ok(());
    }
    if is_v22_or_later(tag) {
        install_v22_runtime(client, version, vendor).await
    } else {
        install_v20_runtime(client, version).await
    }
}

// ---------------------------------------------------------------------------------------------
// V2.2 (bogdy engine): every card needs Microsoft's D3D12Core 1.620.2 and SDL3 3.4.22 beside the
// program; an AMD card AMD's FSR (fsr\), an NVIDIA card NVIDIA's Streamline (streamline\:
// DLSS frame generation, Reflex) and DLSS / DLSS Ray Reconstruction (dlss\). Never both.

const V22_SDL3_ARCHIVE: &str = "274a51d063f1e66dc4a529af80e52e5f9de382be3f045b84f0560d76b277f417";
const V22_SDL3_FILE: &str = "6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1";
const V22_SDL3_LICENSE: &str = "1c040b8271b37e5076359f8fd54240e371114112924d2df81ef87c7d6a1dfdfd";

/// Intel XeSS SDK 3.0.2 (official Intel release; archive SHA-256 checked 2026-12-12). The
/// V2.2 engine loads XeSS upscaling and XeSS frame generation from `xess\` beside the program, on
/// any card, so these files are shared by AMD and NVIDIA.
const V22_XESS_ARCHIVE: &str = "88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990";
/// (archive entry, file beside the program, SHA-256)
pub const V22_XESS_FILES: [(&str, &str, &str); 4] = [
    ("bin/libxess.dll", "xess/libxess.dll", "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7"),
    ("bin/libxess_fg.dll", "xess/libxess_fg.dll", "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27"),
    ("bin/libxell.dll", "xess/libxell.dll", "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7"),
    ("LICENSE.txt", "xess/LICENSE.txt", "784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df"),
];

/// Whether `path` is a file whose SHA-256 is `hash` (read in chunks: some DLLs are 77 MB).
pub fn file_ok(path: &Path, hash: &str) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else { return false };
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    hex::encode(hasher.finalize()) == hash
}

/// Every runtime file a V2.2 start needs on the card `vendor`, with its pinned SHA-256
/// (relative to the version folder). NVIDIA's and AMD's files are never both listed.
pub fn v22_pins(vendor: &str) -> Vec<(&'static str, &'static str)> {
    let mut pins = vec![("D3D12/D3D12Core.dll", V20_D3D12_FILE), ("SDL3.dll", V22_SDL3_FILE)];
    pins.extend(V22_XESS_FILES.iter().filter(|(_, n, _)| n.ends_with(".dll")).map(|(_, n, h)| (*n, *h)));
    if vendor == "NVIDIA" {
        pins.extend(V22_NVIDIA_FILES.iter().filter(|p| p.name.ends_with(".dll")).map(|p| (p.name, p.sha256)));
    } else {
        pins.extend(V20_FSR_DIR_NAMES.into_iter().zip(V20_FSR_HASHES));
    }
    pins
}

const V20_FSR_DIR_NAMES: [&str; 3] = ["fsr/amd_fidelityfx_loader_dx12.dll", "fsr/amd_fidelityfx_upscaler_dx12.dll", "fsr/amd_fidelityfx_framegeneration_dx12.dll"];

// V2.4.0 ships FSR and XeSS for every GPU. DLSS is optional.
fn missing_base(version: &Path) -> Vec<(&'static str, &'static str)> {
    v22_pins("AMD").into_iter().filter(|(name, hash)| !file_ok(&version.join(name), hash)).collect()
}

fn nv_ready(version: &Path) -> bool {
    V22_NVIDIA_FILES.iter().all(|pin| file_ok(&version.join(pin.name), pin.sha256))
}

/// A failed download never removes a working library or replaces user settings.
async fn repair_base(version: &Path) -> Result<(), String> {
    let missing = missing_base(version);
    if missing.is_empty() {
        return Ok(());
    }
    let root = version.parent().ok_or("Missing versions directory")?;
    let archive = root.join(format!("{}.zip", crate::ZIP_SHA));
    if !file_ok(&archive, crate::ZIP_SHA) {
        let temp = root.join(format!(".repair-{}", std::process::id()));
        std::fs::create_dir(&temp).map_err(|e| format!("GTAHub repair: {e}"))?;
        let part = temp.join("engine.zip.part");
        let result = crate::download_engine(&crate::pinned_engine(), &part, |_, _| {}).await;
        let result = result.and_then(|_| std::fs::rename(&part, &archive).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::remove_dir(&temp);
        result?;
    }
    let version = version.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        for (name, hash) in missing {
            let path = version.join(name);
            let dir = path.parent().ok_or("Invalid library path")?;
            if dir.is_symlink() || path.is_symlink() {
                return Err(format!("Unexpected link: {name}"));
            }
            let mut data = Vec::new();
            zip.by_name(name).map_err(|e| format!("{name}: {e}"))?.take(96 << 20)
                .read_to_end(&mut data).map_err(|e| e.to_string())?;
            if sha256(&data) != hash {
                return Err(format!("{name}: SHA-256 mismatch"));
            }
            crate::game_blocks_versions()?;
            write_runtime(&path, &data, true)?;
            if !file_ok(&path, hash) {
                return Err(format!("Verification failed: {name}"));
            }
        }
        Ok(())
    }).await.map_err(|e| e.to_string())?
}

/// Takes away pinned files whose contents are not the pinned ones, so a repair cannot reuse them.
fn remove_mismatched(version: &Path, vendor: &str) {
    for (name, hash) in v22_pins(vendor) {
        let path = version.join(name);
        if path.exists() && !file_ok(&path, hash) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Whether an Intel XeSS DLL the V2.2 engine loads is missing (the licence text is not needed to start).
#[cfg(test)]
fn xess_missing(version: &Path) -> bool {
    V22_XESS_FILES.iter().filter(|(_, name, _)| name.ends_with(".dll")).any(|(_, name, _)| !file_present(&version.join(name)))
}

/// Restore missing XeSS files only from a local archive with the pinned hash.
async fn install_xess(_client: &reqwest::Client, version: &Path) -> Result<(), String> {
    if V22_XESS_FILES.iter().all(|(_, name, _)| file_present(&version.join(name))) {
        return Ok(());
    }
    let archive = cached_provider(V22_XESS_ARCHIVE).map_err(|e| format!("Intel XeSS: {e}"))?;
    xess_from_archive(&archive, version)
}

fn xess_from_archive(archive: &[u8], version: &Path) -> Result<(), String> {
    for (entry, name, hash) in V22_XESS_FILES {
        let path = version.join(name);
        if !file_present(&path) {
            let bytes = archive_member(archive, V22_XESS_ARCHIVE, entry, hash).map_err(|e| format!("Intel XeSS: {e}"))?;
            save_runtime(&path, &bytes)?;
        }
    }
    Ok(())
}

/// NVIDIA's files out of the pinned Streamline v2.14.16 release (each signed by NVIDIA
/// Corporation; checked 2026-12-12), named by the folder the V2.2 engine reads them from.
pub const V22_NVIDIA_FILES: &[crate::nvidia::Pinned] = &[
    crate::nvidia::Pinned { entry: "bin/x64/sl.interposer.dll", name: "streamline/sl.interposer.dll", size: 652_928, sha256: "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf" },
    crate::nvidia::Pinned { entry: "bin/x64/sl.common.dll", name: "streamline/sl.common.dll", size: 843_904, sha256: "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75" },
    crate::nvidia::Pinned { entry: "bin/x64/sl.dlss.dll", name: "streamline/sl.dlss.dll", size: 422_016, sha256: "18871eea87c90345da97d8109faa81ea7d5840e8d99b51b55b0e46cfa177f84e" },
    crate::nvidia::Pinned { entry: "bin/x64/sl.dlss_g.dll", name: "streamline/sl.dlss_g.dll", size: 637_056, sha256: "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f" },
    crate::nvidia::Pinned { entry: "bin/x64/sl.reflex.dll", name: "streamline/sl.reflex.dll", size: 388_736, sha256: "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122" },
    crate::nvidia::Pinned { entry: "bin/x64/sl.pcl.dll", name: "streamline/sl.pcl.dll", size: 360_064, sha256: "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770" },
    crate::nvidia::Pinned { entry: "bin/x64/nvngx_dlssg.dll", name: "streamline/nvngx_dlssg.dll", size: 7_506_544, sha256: "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7" },
    crate::nvidia::Pinned { entry: "license.txt", name: "streamline/license.txt", size: 1_591, sha256: "7b6f23e7d6f3ad6292f9308d2b42cdc3d82ae4e9b2abb55f230279d83bedd43d" },
    crate::nvidia::Pinned { entry: "bin/x64/reflex.license.txt", name: "streamline/reflex.license.txt", size: 20_504, sha256: "ebf83c07fb3b2939908c3795d887afde3161c89a28ba391724efc784ce1bdabe" },
    crate::nvidia::Pinned { entry: "bin/x64/nvngx_dlss.dll", name: "dlss/nvngx_dlss.dll", size: 58_956_912, sha256: "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e" },
    crate::nvidia::Pinned { entry: "bin/x64/nvngx_dlssd.dll", name: "dlss/nvngx_dlssd.dll", size: 48_343_664, sha256: "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee" },
    crate::nvidia::Pinned { entry: "bin/x64/nvngx_dlss.license.txt", name: "dlss/nvngx_dlss.license.txt", size: 26_727, sha256: "3027f23ca5a46dd9cb8183fbd522983a86f64d7daac5982912bf9f214671f294" },
];

fn nvidia_file_present(version: &Path, pin: &crate::nvidia::Pinned) -> bool {
    version.join(pin.name).metadata().is_ok_and(|m| m.is_file() && m.len() == pin.size)
}

/// Whether a V2.2 folder lacks a file the card `vendor` needs.
pub fn v22_runtime_missing(version: &Path, vendor: &str) -> bool {
    // Each pinned DLL checked by SHA-256, not only by being there (a damaged or swapped file counts as missing).
    vc_runtime_missing(version) || v22_pins(vendor).into_iter().any(|(name, hash)| !file_ok(&version.join(name), hash))
        || (vendor == "NVIDIA" && V22_NVIDIA_FILES.iter().any(|p| !nvidia_file_present(version, p)))
}

/// One file out of a downloaded archive: the archive and the file both checked.
fn archive_member(archive: &[u8], archive_hash: &str, entry: &str, file_hash: &str) -> Result<Vec<u8>, String> {
    if sha256(archive) != archive_hash {
        return Err("the official archive is not the expected one: nothing was installed".into());
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).map_err(|e| e.to_string())?;
    let member = zip.by_name(entry).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    member.take(96 << 20).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if sha256(&bytes) != file_hash {
        return Err(format!("{entry} is not the expected file: nothing was installed"));
    }
    Ok(bytes)
}

/// Restore cached SDK files after checking their pinned SHA-256. Only Microsoft
/// prerequisites can be downloaded separately.
pub async fn install_v22_runtime(client: &reqwest::Client, version: &Path, vendor: &str) -> Result<(), String> {
    install_vc_runtime(client, version).await?;
    remove_mismatched(version, vendor);
    let core = version.join("D3D12/D3D12Core.dll");
    if !file_present(&core) {
        let package = runtime_download(client, V20_D3D12_URL, V20_D3D12_PACKAGE).await?;
        let dll = runtime_from(&package, V20_D3D12_PACKAGE, V20_D3D12_FILE)?;
        save_runtime(&core, &dll)?;
    }
    let sdl = version.join("SDL3.dll");
    if !file_present(&sdl) {
        let archive = cached_provider(V22_SDL3_ARCHIVE).map_err(|e| format!("SDL3: {e}"))?;
        save_runtime(&sdl, &archive_member(&archive, V22_SDL3_ARCHIVE, "SDL3.dll", V22_SDL3_FILE)?)?;
        let license = version.join("SDL3-LICENSE.txt");
        if !file_present(&license) {
            save_runtime(&license, &archive_member(&archive, V22_SDL3_ARCHIVE, "LICENSE.txt", V22_SDL3_LICENSE)?)?;
        }
    }
    install_xess(client, version).await?;
    if vendor == "NVIDIA" {
        if V22_NVIDIA_FILES.iter().any(|p| !nvidia_file_present(version, p)) {
            crate::nvidia::repair(version).await?;
        }
    } else {
        let fsr = version.join("fsr");
        for (name, hash) in FSR_FILES.into_iter().zip(V20_FSR_HASHES) {
            let path = fsr.join(name);
            if !file_present(&path) {
                let bytes = cached_provider(hash).map_err(|e| format!("{name}: {e}"))?;
                save_runtime(&path, &bytes)?;
            }
        }
    }
    Ok(())
}

pub fn v20_runtime_missing(version: &Path) -> bool {
    fsr_missing(&version.join("fsr")) || !file_present(&version.join("D3D12/D3D12Core.dll"))
}

/// Every checked download is kept by its SHA-256, so another version (or a reinstall) takes it from
/// disk: each file is fetched from its maker once per PC.
async fn runtime_download(client: &reqwest::Client, url: &str, hash: &str) -> Result<Vec<u8>, String> {
    if url != V20_D3D12_URL { return Err(REINSTALL.into()); }
    let keep = crate::local_app_data().ok().map(|d| d.join("ReZ").join("launcher").join("downloads"));
    if let Some(bytes) = keep.as_deref().and_then(|d| kept_download(d, hash)) {
        return Ok(bytes);
    }
    let bytes = fetch_download(client, url, hash).await?;
    if let Some(dir) = keep.as_deref() {
        keep_download(dir, hash, &bytes);
    }
    Ok(bytes)
}

/// External SDKs are never fetched. Accept a cached copy only after hash verification.
fn cached_provider(hash: &str) -> Result<Vec<u8>, String> {
    let dir = crate::local_app_data()?.join("ReZ").join("launcher").join("downloads");
    kept_download(&dir, hash).ok_or_else(|| REINSTALL.to_string())
}

/// The kept copy of `hash`, if it is there and still matches.
fn kept_download(dir: &Path, hash: &str) -> Option<Vec<u8>> {
    std::fs::read(dir.join(hash)).ok().filter(|b| sha256(b) == hash)
}

/// Best effort: a copy that cannot be written only means a download next time.
fn keep_download(dir: &Path, hash: &str, bytes: &[u8]) {
    let part = dir.join(format!("{hash}.{}.part", std::process::id()));
    if std::fs::create_dir_all(dir).is_ok() && std::fs::write(&part, bytes).is_ok() && std::fs::rename(&part, dir.join(hash)).is_err() {
        // A wrong copy left under that name is replaced.
        let _ = std::fs::remove_file(dir.join(hash));
        let _ = std::fs::rename(&part, dir.join(hash));
    }
    let _ = std::fs::remove_file(part);
}

#[test]
fn should_reuse_a_kept_download_only_while_its_hash_matches() {
    let dir = std::env::temp_dir().join(format!("kept-download-{}", std::process::id()));
    let hash = sha256(b"runtime");
    assert_eq!(kept_download(&dir, &hash), None);
    keep_download(&dir, &hash, b"runtime");
    assert_eq!(kept_download(&dir, &hash).as_deref(), Some(&b"runtime"[..]));
    std::fs::write(dir.join(&hash), b"broken").unwrap();
    assert_eq!(kept_download(&dir, &hash), None);
    keep_download(&dir, &hash, b"runtime");
    assert!(kept_download(&dir, &hash).is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

async fn fetch_download(client: &reqwest::Client, url: &str, hash: &str) -> Result<Vec<u8>, String> {
    let mut response = client.get(url).timeout(std::time::Duration::from_secs(120))
        .send().await.and_then(reqwest::Response::error_for_status).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > 128 * 1024 * 1024 {
            return Err("runtime download exceeds the size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if sha256(&bytes) != hash {
        return Err("official runtime download failed SHA-256 verification".into());
    }
    Ok(bytes)
}

fn save_runtime(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_runtime(path, bytes, false)
}

fn write_runtime(path: &Path, bytes: &[u8], replace: bool) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_PART: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT_PART.fetch_add(1, Ordering::Relaxed);
    let part = path.with_extension(format!("dll.{}.{sequence}.part", std::process::id()));
    std::fs::create_dir_all(path.parent().ok_or("runtime path has no parent")?).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(&part).map_err(|e| e.to_string())?;
    let result = file.write_all(bytes);
    drop(file);
    let result = result.and_then(|_| {
        if !replace && file_present(path) {
            Ok(())
        } else {
            std::fs::rename(&part, path)
        }
    });
    let _ = std::fs::remove_file(part);
    result.map_err(|e| e.to_string())
}

/// Repair the official V2.0 ZIP, which ships without the AMD and Microsoft runtimes.
pub async fn install_v20_runtime(client: &reqwest::Client, version: &Path) -> Result<(), String> {
    let fsr = version.join("fsr");
    for (name, hash) in FSR_FILES.into_iter().zip(V20_FSR_HASHES) {
        let path = fsr.join(name);
        if !file_present(&path) {
            let bytes = cached_provider(hash).map_err(|e| format!("{name}: {e}"))?;
            save_runtime(&path, &bytes)?;
        }
    }
    let core = version.join("D3D12/D3D12Core.dll");
    if !file_present(&core) {
        let package = runtime_download(client, V20_D3D12_URL, V20_D3D12_PACKAGE).await?;
        let dll = runtime_from(&package, V20_D3D12_PACKAGE, V20_D3D12_FILE)?;
        save_runtime(&core, &dll)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Microsoft Visual C++ Redistributable (x64), which the V2.2 program and SDL3 link against. It
// installs system-wide (administrator: Windows asks), so it is fetched only when missing, from
// Microsoft's permanent link, and run only when Windows says it is signed by Microsoft.

const VC_REDIST_URL: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";
const VC_FILES: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];

fn system32() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32")
}

/// Whether a Visual C++ runtime library is missing from `system`.
pub fn vc_runtime_missing_in(system: &Path) -> bool {
    VC_FILES.iter().any(|f| !file_present(&system.join(f)))
}

/// Missing both beside the program (a package may carry them app-local) and in Windows.
#[cfg(not(launcher_windows))]
pub fn vc_runtime_missing(_version: &Path) -> bool {
    // Proton's own prefix carries the Visual C++ libraries; nothing to install.
    false
}

#[cfg(launcher_windows)]
pub fn vc_runtime_missing(version: &Path) -> bool {
    vc_runtime_missing_in(version) && vc_runtime_missing_in(&system32())
}

/// vc_redist's own exit codes that mean "installed": 0, 3010 (restart pending), 1638 (newer there).
pub fn vc_exit_ok(code: u32) -> bool {
    matches!(code, 0 | 1638 | 3010)
}

/// Windows' Authenticode verdict on `file`: valid and signed by Microsoft Corporation.
#[cfg(launcher_windows)]
fn signed_by_microsoft(file: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    let shell = system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let script = "$s = Get-AuthenticodeSignature -LiteralPath $env:REZ_CHECK_FILE; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match '(^|, )O=Microsoft Corporation(,|$)') { exit 0 } else { exit 1 }";
    std::process::Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("REZ_CHECK_FILE", file)
        .creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Installs the Visual C++ runtime when missing (Windows asks for administrator rights).
#[cfg(not(launcher_windows))]
pub async fn install_vc_runtime(_client: &reqwest::Client, _version: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(launcher_windows)]
pub async fn install_vc_runtime(client: &reqwest::Client, version: &Path) -> Result<(), String> {
    if !vc_runtime_missing(version) {
        return Ok(());
    }
    let mut response = client.get(VC_REDIST_URL).timeout(std::time::Duration::from_secs(180))
        .send().await.and_then(reqwest::Response::error_for_status).map_err(|e| e.to_string())?;
    let host_ok = response.url().host_str().is_some_and(|h| h.ends_with(".microsoft.com") || h == "aka.ms");
    if response.url().scheme() != "https" || !host_ok {
        return Err("Visual C++: unexpected download address".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > 64 * 1024 * 1024 {
            return Err("Visual C++: download exceeds the size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let dir = std::env::temp_dir().join(format!("victory-vcredist-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let exe = dir.join("vc_redist.x64.exe");
    std::fs::write(&exe, &bytes).map_err(|e| e.to_string())?;
    // Held open with read-only sharing from the signature check until the run ends: nobody can
    // write, rename or delete the checked file in between (the installer itself only reads it).
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).share_mode(0x1 /* FILE_SHARE_READ */).open(&exe).map_err(|e| e.to_string())?
    };
    let mut checked = Vec::new();
    (&lock).read_to_end(&mut checked).map_err(|e| e.to_string())?;
    let result = if checked != bytes {
        Err("Visual C++: the downloaded installer changed on disk: nothing was run".to_string())
    } else if !signed_by_microsoft(&exe) {
        Err("Visual C++: the download is not signed by Microsoft: nothing was run".to_string())
    } else {
        let exe2 = exe.clone();
        let run = tauri::async_runtime::spawn_blocking(move || crate::nvidia::run_elevated(&exe2, "/install /quiet /norestart")).await.map_err(|e| e.to_string())?;
        match run {
            Ok(()) => Ok(()),
            Err(e) if e.rsplit(' ').next().and_then(|c| c.parse().ok()).is_some_and(vc_exit_ok) => Ok(()),
            Err(e) => Err(format!("Visual C++: {e}")),
        }
    };
    drop(lock);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// The runtime out of Microsoft's package, both checked.
fn runtime_from(package: &[u8], package_hash: &str, file_hash: &str) -> Result<Vec<u8>, String> {
    if sha256(package) != package_hash {
        return Err("Microsoft's package is not the expected one: nothing was installed".into());
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).map_err(|e| e.to_string())?;
    let entry = archive.by_name(D3D12_ENTRY).map_err(|e| e.to_string())?;
    let mut dll = Vec::new();
    entry.take(16 << 20).read_to_end(&mut dll).map_err(|e| e.to_string())?;
    if sha256(&dll) != file_hash {
        return Err("D3D12Core.dll is not the expected one: nothing was installed".into());
    }
    Ok(dll)
}

/// Downloads Microsoft's Direct3D 12 runtime into `version`'s `D3D12` folder.
pub async fn install_d3d12(client: reqwest::Client, version: PathBuf) -> Result<(), String> {
    let r = client.get(D3D12_URL).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("NuGet answered {}", r.status()));
    }
    let package = r.bytes().await.map_err(|e| e.to_string())?;
    let dll = runtime_from(&package, D3D12_PACKAGE, D3D12_FILE)?;
    let dir = version.join("D3D12");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join("D3D12Core.dll.part");
    std::fs::write(&part, dll).map_err(|e| e.to_string())?;
    std::fs::rename(&part, dir.join("D3D12Core.dll")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-providers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn should_pin_xess_files_in_the_folder_the_engine_reads() {
        assert_eq!(V22_XESS_ARCHIVE.len(), 64);
        for (_, name, hash) in V22_XESS_FILES {
            assert!(name.starts_with("xess/"), "{name}");
            assert_eq!(hash.len(), 64);
            assert!(hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{hash}");
        }
    }

    #[test]
    fn should_miss_xess_until_every_dll_is_there() {
        let dir = scratch("xess");
        assert!(xess_missing(&dir));
        std::fs::create_dir_all(dir.join("xess")).unwrap();
        for (_, name, _) in &V22_XESS_FILES[..2] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        assert!(xess_missing(&dir));
        std::fs::write(dir.join(V22_XESS_FILES[2].1), b"x").unwrap();
        assert!(!xess_missing(&dir), "the licence text is not needed to start");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_refuse_a_xess_archive_with_another_hash() {
        let dir = scratch("xess-bad");
        let err = xess_from_archive(b"not the official archive", &dir).unwrap_err();
        assert!(err.contains("Intel XeSS"), "{err}");
        assert!(!dir.join("xess").exists(), "nothing written on a hash mismatch");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_refuse_legacy_fsr_installer() {
        let missing = Path::new("no-script");
        assert!(install_fsr(missing, missing).unwrap_err().contains("GTAHub"));
    }

    #[test]
    fn should_say_why_frame_generation_would_not_run() {
        assert_eq!(picture_warnings("series-s-fsr", "2", true), ["fsr"]);
        assert_eq!(picture_warnings("1080p-fsr", "0", true), ["fsr"]);
        assert!(picture_warnings("series-s-fsr", "2", false).is_empty());
        assert_eq!(picture_warnings("1080p-to-1440p", "2", false), ["fgpic"]);
        assert_eq!(picture_warnings("series-s", "2", true), ["fgpic"]);
        assert!(picture_warnings("native-1440p", "0", true).is_empty());
    }

    #[test]
    fn should_miss_the_sdk_until_every_library_is_there() {
        let dir = scratch("fsr");
        assert!(fsr_missing(&dir));
        for f in &FSR_FILES[..2] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        assert!(fsr_missing(&dir));
        std::fs::write(dir.join(FSR_FILES[2]), b"").unwrap();
        assert!(fsr_missing(&dir), "an empty file is no library");
        std::fs::write(dir.join(FSR_FILES[2]), b"x").unwrap();
        assert!(!fsr_missing(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_offer_the_runtime_on_windows_10_below_shader_model_66_alone() {
        let dir = scratch("d3d12");
        assert!(needs_d3d12(Some(19045), Some(false), &dir));
        assert!(!needs_d3d12(Some(19045), Some(true), &dir));
        assert!(!needs_d3d12(Some(19045), None, &dir));
        assert!(!needs_d3d12(Some(26220), Some(false), &dir));
        std::fs::create_dir_all(dir.join("D3D12")).unwrap();
        std::fs::write(dir.join("D3D12").join("D3D12Core.dll"), b"x").unwrap();
        assert!(!needs_d3d12(Some(19045), Some(false), &dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_repair_only_v200_when_its_runtime_is_missing() {
        let dir = std::env::temp_dir().join(format!("victory-rt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("fsr")).unwrap();
        assert!(runtime_repair_needed("v2.0.0", &dir, "AMD"));
        assert!(!runtime_repair_needed("v1.8.0", &dir, "AMD"), "other versions keep their own packaging");
        for f in FSR_FILES {
            std::fs::write(dir.join("fsr").join(f), b"x").unwrap();
        }
        assert!(runtime_repair_needed("v2.0.0", &dir, "AMD"), "D3D12Core still missing");
        save_runtime(&dir.join("D3D12/D3D12Core.dll"), b"y").unwrap();
        assert!(!runtime_repair_needed("v2.0.0", &dir, "AMD"));
        // A second save over a present file keeps it and leaves no part file behind.
        save_runtime(&dir.join("D3D12/D3D12Core.dll"), b"z").unwrap();
        assert_eq!(std::fs::read(dir.join("D3D12/D3D12Core.dll")).unwrap(), b"y");
        assert_eq!(std::fs::read_dir(dir.join("D3D12")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reject disabled requests before consulting the cache or the network.
    #[test]
    fn should_reject_non_microsoft_download_before_network() {
        let client = reqwest::Client::new();
        let err = tauri::async_runtime::block_on(runtime_download(&client, "", V20_FSR_HASHES[0])).unwrap_err();
        assert_eq!(err, REINSTALL);
    }

    #[test]
    fn should_treat_v220_and_later_as_v22() {
        for tag in ["v2.2.0", "v2.2.0-test1", "v2.2.1", "v2.10.0", "v3.0.0"] {
            assert!(is_v22_or_later(tag), "{tag}");
            assert!(runtime_repair_for(tag), "{tag}");
        }
        for tag in ["v2.1.0", "v2.0.0", "v1.8.0", "v0.2.0-beta.23", "latest", "v2.2"] {
            assert!(!is_v22_or_later(tag), "{tag}");
        }
        assert!(runtime_repair_for("v2.0.0"));
        assert!(!runtime_repair_for("v2.1.0"), "V2.1's ZIP carries its own runtime");
    }

    #[test]
    fn should_not_touch_v210_whatever_is_missing() {
        let dir = scratch("v21");
        assert!(!runtime_repair_needed("v2.1.0", &dir, "AMD"));
        assert!(!runtime_repair_needed("v2.1.0", &dir, "NVIDIA"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_ask_v22_for_the_cards_own_files_only() {
        let amd = v22_pins("AMD");
        let nvidia = v22_pins("NVIDIA");
        for shared in ["D3D12/D3D12Core.dll", "SDL3.dll", "xess/libxess.dll", "xess/libxess_fg.dll", "xess/libxell.dll"] {
            assert!(amd.iter().any(|(n, _)| *n == shared) && nvidia.iter().any(|(n, _)| *n == shared), "{shared} on every card");
        }
        assert!(amd.iter().all(|(n, _)| !n.starts_with("streamline/") && !n.starts_with("dlss/")), "no NVIDIA file on AMD");
        assert!(nvidia.iter().all(|(n, _)| !n.starts_with("fsr/")), "no AMD file on NVIDIA");
        assert_eq!(V20_FSR_DIR_NAMES.map(|n| n.trim_start_matches("fsr/")), FSR_FILES);
        // Files that are there but are not the pinned ones count as missing, and the repair takes them away.
        let dir = scratch("v22");
        for (name, _) in &amd {
            save_runtime(&dir.join(name), b"x").unwrap();
        }
        assert!(runtime_repair_needed("v2.2.0", &dir, "AMD"), "a swapped DLL is not accepted");
        remove_mismatched(&dir, "AMD");
        assert!(amd.iter().all(|(n, _)| !dir.join(n).exists()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_check_a_file_by_its_sha256() {
        let dir = scratch("fileok");
        let f = dir.join("a.dll");
        std::fs::write(&f, b"abc").unwrap();
        assert!(file_ok(&f, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        assert!(!file_ok(&f, &"0".repeat(64)));
        assert!(!file_ok(&dir.join("none.dll"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn should_keep_nvidia_files_in_the_engines_folders() {
        assert!(V22_NVIDIA_FILES.iter().all(|p| p.name.starts_with("streamline/") || p.name.starts_with("dlss/")));
        for need in ["streamline/sl.interposer.dll", "streamline/sl.reflex.dll", "streamline/sl.dlss_g.dll", "dlss/nvngx_dlss.dll", "dlss/nvngx_dlssd.dll"] {
            assert!(V22_NVIDIA_FILES.iter().any(|p| p.name == need), "{need}");
        }
        assert!(V22_NVIDIA_FILES.iter().all(|p| p.sha256.len() == 64 && !p.name.contains("fidelityfx")));
    }

    #[test]
    fn should_see_a_missing_vc_runtime_and_take_its_installed_codes() {
        let dir = scratch("vc");
        assert!(vc_runtime_missing_in(&dir));
        for f in VC_FILES {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        assert!(!vc_runtime_missing_in(&dir));
        assert!(vc_exit_ok(0) && vc_exit_ok(3010) && vc_exit_ok(1638) && !vc_exit_ok(1603));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A real V2.2 test folder (`REZ_V22_TEST_DIR`, a V2.2 test package's folder) copied to a temp
    /// folder, repaired for each card: what is already there is never fetched again (run with --ignored).
    #[test]
    #[ignore]
    fn should_repair_a_real_v22_folder() {
        let Some(src) = std::env::var_os("REZ_V22_TEST_DIR") else { return };
        let client = reqwest::Client::builder().https_only(true).build().unwrap();
        for vendor in ["AMD", "NVIDIA"] {
            let dir = scratch(&format!("v22real-{vendor}"));
            for name in ["rez-engine.exe", "SDL3.dll", "D3D12", "fsr", "xess", "streamline", "dlss"] {
                let from = Path::new(&src).join(name);
                if from.is_file() {
                    std::fs::copy(&from, dir.join(name)).unwrap();
                } else if from.is_dir() {
                    std::fs::create_dir_all(dir.join(name)).unwrap();
                    for e in std::fs::read_dir(&from).unwrap().flatten().filter(|e| e.path().is_file()) {
                        std::fs::copy(e.path(), dir.join(name).join(e.file_name())).unwrap();
                    }
                }
            }
            let before = runtime_repair_needed("v2.2.0", &dir, vendor);
            if before {
                tauri::async_runtime::block_on(install_v22_runtime(&client, &dir, vendor)).unwrap();
            }
            assert!(!runtime_repair_needed("v2.2.0", &dir, vendor), "{vendor}");
            eprintln!("{vendor}: repair needed before = {before}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn should_refuse_another_archive() {
        assert!(archive_member(b"not it", V22_SDL3_ARCHIVE, "SDL3.dll", V22_SDL3_FILE).is_err());
    }

    #[test]
    fn should_refuse_another_package() {
        assert!(runtime_from(b"not the package", D3D12_PACKAGE, D3D12_FILE).is_err());
    }

    /// Downloads Microsoft's package (run with --ignored).
    #[test]
    #[ignore]
    fn installs_the_pinned_runtime() {
        let dir = scratch("real");
        tauri::async_runtime::block_on(install_d3d12(crate::client().unwrap(), dir.clone())).unwrap();
        let dll = std::fs::read(dir.join("D3D12").join("D3D12Core.dll")).unwrap();
        assert_eq!(sha256(&dll), D3D12_FILE);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
