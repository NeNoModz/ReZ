//! Save the actual compute shader and root signature accepted by D3D12 for offline ISA analysis.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::Stage;

pub(super) fn save(stage: &Stage, pipeline: &str, dxil: &[u8], root: &[u8]) {
    let hash = stage.shader.hash.as_str();
    if !matches!(
        hash,
        "2dc364df5d3278b8" | "39f0e9aeb156a61c" | "f8425d3c03df62a0"
    ) {
        return;
    }
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    let Some(folder) = FOLDER.get_or_init(|| {
        std::env::var_os("REZ_GENESIS_V_SHADER_SAVE")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    }) else {
        return;
    };
    let path = folder.join(format!("{hash}-{pipeline}"));
    match write_pair(&path, dxil, root) {
        Ok(true) => tracing::info!(
            hash,
            pipeline,
            path = %path.display(),
            bytes = dxil.len(),
            replaced = stage.translated().replaced,
            fallback = stage.fallback,
            "Genesis V compute pipeline saved"
        ),
        Ok(false) => (),
        Err(error) => {
            tracing::warn!(hash, pipeline, path = %path.display(), %error, "Genesis V compute pipeline export failed")
        }
    }
}

fn write_pair(path: &Path, dxil: &[u8], root: &[u8]) -> io::Result<bool> {
    let pair_exists =
        || path.join("shader.dxil").is_file() && path.join("root-signature.bin").is_file();
    if pair_exists() {
        // The directory name includes the existing pipeline digest of both inputs.
        return Ok(false);
    }
    let parent = path
        .parent()
        .expect("pipeline capture has an output directory");
    std::fs::create_dir_all(parent)?;
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let staging = parent.join(format!(
        ".capture-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Relaxed)
    ));
    std::fs::create_dir(&staging)?;
    let written = (|| {
        std::fs::write(staging.join("shader.dxil"), dxil)?;
        std::fs::write(staging.join("root-signature.bin"), root)?;
        publish_pair(&staging, path)
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_dir_all(staging);
        if pair_exists() {
            // Another compiler worker or process already published this pair.
            return Ok(false);
        }
        return Err(error);
    }
    Ok(true)
}

#[cfg(windows)]
fn publish_pair(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    // Both directories are siblings. Use their canonical parent to support
    // long paths and avoid the default rename's replacement flag on Windows.
    let parent = from.parent().expect("staging directory has a parent").canonicalize()?;
    let wide = |path: &Path| {
        parent.join(path.file_name().expect("capture directory has a name"))
            .as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<_>>()
    };
    let from = wide(from);
    let to = wide(to);
    // SAFETY: both paths are live, NUL-terminated buffers. Zero flags
    // require a same-volume move and prohibit replacing any destination.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
fn publish_pair(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    #[test]
    fn publishes_one_complete_pair_and_retries_failed_writes() {
        let folder =
            std::env::temp_dir().join(format!("rez-shader-profile-test-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("pipeline");
        std::fs::write(&path, b"existing file").unwrap();
        assert!(write_pair(&path, b"dxil", b"root").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"existing file");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_file(&path).unwrap();

        let ready = Barrier::new(8);
        let wins = std::thread::scope(|threads| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    threads.spawn(|| {
                        ready.wait();
                        write_pair(&path, b"dxil", b"root").unwrap()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|t| t.join().unwrap())
                .filter(|won| *won)
                .count()
        });
        assert_eq!(wins, 1);
        assert_eq!(std::fs::read(path.join("shader.dxil")).unwrap(), b"dxil");
        assert_eq!(
            std::fs::read(path.join("root-signature.bin")).unwrap(),
            b"root"
        );
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
