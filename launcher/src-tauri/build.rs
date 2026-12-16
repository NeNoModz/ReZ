// SPDX-License-Identifier: GPL-3.0-or-later
// The launcher's icon (window, taskbar and the program file) is the project's logo (16 to 256
// pixels). The repository keeps only text, so the .ico file is stored as base64 in
// `launcher\branding\logo-ico.json` (one JSON string); `icons\icon.ico` is its decoded copy for Tauri.

fn decode_base64(text: &str) -> Vec<u8> {
    fn value(c: u8) -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("launcher/branding/logo-ico.json: not base64"),
        }
    }
    let digits: Vec<u8> = text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'"' && *c != b'=')
        .collect();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c) << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    out
}

/// The largest PNG inside an .ico file (Windows icons keep their 256 px size as a PNG): the
/// window icon the Linux build needs (`icons/icon.png`).
fn largest_png(ico: &[u8]) -> Option<Vec<u8>> {
    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let count = usize::from(u16::from_le_bytes([*ico.get(4)?, *ico.get(5)?]));
    let mut best: Option<(u32, Vec<u8>)> = None;
    for i in 0..count {
        let e = ico.get(6 + i * 16..6 + i * 16 + 16)?;
        let width = if e[0] == 0 { 256 } else { u32::from(e[0]) };
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let at = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        let data = ico.get(at..at.checked_add(size)?)?;
        if data.starts_with(&PNG) && best.as_ref().is_none_or(|(w, _)| width > *w) {
            best = Some((width, data.to_vec()));
        }
    }
    best.map(|(_, d)| d)
}

fn main() {
    // `launcher_windows`: the Windows pieces. REZ_PRETEND_LINUX=1 leaves it off on a Windows PC,
    // so `cargo check` there type-checks the Linux build's code (the `windows` crate stays available).
    println!("cargo:rustc-check-cfg=cfg(launcher_windows)");
    println!("cargo:rerun-if-env-changed=REZ_PRETEND_LINUX");
    let target_windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    if target_windows && std::env::var_os("REZ_PRETEND_LINUX").is_none() {
        println!("cargo:rustc-cfg=launcher_windows");
    }
    let logo = std::path::Path::new("..")
        .join("branding")
        .join("logo-ico.json");
    let icon = std::path::Path::new("icons").join("icon.ico");
    let text = std::fs::read_to_string(&logo).expect("launcher/branding/logo-ico.json");
    let bytes = decode_base64(&text);
    assert!(
        bytes.starts_with(&[0, 0, 1, 0]),
        "launcher/branding/logo-ico.json is not an .ico file"
    );
    if std::fs::read(&icon).ok().as_deref() != Some(bytes.as_slice()) {
        std::fs::create_dir_all("icons").expect("icons folder");
        std::fs::write(&icon, &bytes).expect("write the icon");
    }
    // Other systems take a PNG for the window icon: the biggest one in the .ico.
    if !target_windows {
        let png = largest_png(&bytes).expect("launcher/branding/logo-ico.json has no PNG size");
        let path = std::path::Path::new("icons").join("icon.png");
        if std::fs::read(&path).ok().as_deref() != Some(png.as_slice()) {
            std::fs::write(&path, png).expect("write the PNG icon");
        }
    }
    println!("cargo:rerun-if-changed=../branding/logo-ico.json");
    tauri_build::build()
}
