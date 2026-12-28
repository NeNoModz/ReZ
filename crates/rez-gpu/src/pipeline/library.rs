//! Optional native D3D12 pipeline libraries. Each shard has a bounded
//! on-disk snapshot. Individual PSO blobs remain the fallback for misses,
//! unsupported drivers, and a shard being serialized by the cache writer.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use rez_shader::emit::host::PipelineDesc;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::DXGI_ADAPTER_DESC1;
use windows::core::{Error, Interface, PCWSTR, Result};

const SWITCH: &str = "REZ_DX12_PIPELINE_LIBRARY";
const SHARDS: usize = 16;
const MAX_KEYS: usize = 1024;
const MAX_BYTES: usize = 16 << 20;
const TAG: &[u8; 8] = b"REZLIB01";
const PREFIX: usize = TAG.len() + 4;

type Key = [u8; 16];

static LIBRARY: OnceLock<Library> = OnceLock::new();
static DIRTY: AtomicBool = AtomicBool::new(false);

struct Library {
    dir: PathBuf,
    device: ID3D12Device1,
    shards: [OnceLock<Option<Mutex<Shard>>>; SHARDS],
}

struct Shard {
    handle: ID3D12PipelineLibrary1,
    // D3D12 can retain the input pointer until the library is released.
    // Struct fields drop in declaration order.
    _input: Vec<u8>,
    keys: Vec<Key>,
    dirty: bool,
    full: bool,
}

pub(crate) fn requested() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| rez_core::switches::var(SWITCH).as_deref() == Some("1"))
}

pub(crate) fn install(device: &ID3D12Device, adapter: &DXGI_ADAPTER_DESC1, driver: Option<u64>) {
    if !requested() {
        return;
    }
    if crate::host::on_wine() || crate::pix::capturing() {
        tracing::info!("pipeline library: using per-PSO blobs on this host");
        return;
    }
    let (Some(dir), Some(driver), Ok(device1)) = (super::blobs::dir(), driver, device.cast::<ID3D12Device1>()) else {
        tracing::info!("pipeline library: cache directory, driver identity or D3D12 interface unavailable");
        return;
    };
    let mut support = D3D12_FEATURE_DATA_SHADER_CACHE::default();
    // SAFETY: support is writable with the size expected for this feature.
    let supported = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_SHADER_CACHE, (&raw mut support).cast(), size_of_val(&support) as u32)
    };
    if supported.is_err() || !support.SupportFlags.contains(D3D12_SHADER_CACHE_SUPPORT_LIBRARY) {
        tracing::info!("pipeline library: device does not report support");
        return;
    }
    let dir = dir.join(format!(
        "dx12-libraries-v1/{:04x}-{:04x}-{:08x}-{:02x}-{driver:016x}",
        adapter.VendorId, adapter.DeviceId, adapter.SubSysId, adapter.Revision,
    ));
    tracing::info!(vendor = adapter.VendorId, device = adapter.DeviceId,
        driver = format_args!("{driver:016x}"), "pipeline library: enabled");
    let _ = LIBRARY.set(Library { dir, device: device1, shards: Default::default() });
}

pub(super) fn active() -> bool {
    LIBRARY.get().is_some()
}

impl Library {
    fn path(&self, index: usize) -> PathBuf {
        self.dir.join(format!("{index:02x}.bin"))
    }

    fn shard(&self, key: Key) -> Option<&Mutex<Shard>> {
        let index = usize::from(key[0] & 15);
        self.shards[index].get_or_init(|| self.open(index).map(Mutex::new)).as_ref()
    }

    fn open(&self, index: usize) -> Option<Shard> {
        if let Ok(file) = File::open(self.path(index)) {
            let mut contents = Vec::new();
            let read = file.take((MAX_BYTES + MAX_KEYS * 16 + PREFIX + 1) as u64).read_to_end(&mut contents);
            if read.is_ok() && let Some((keys, input)) = split_snapshot(contents) {
                // SAFETY: the upload of the snapshot borrows input. Shard
                // retains those bytes until after dropping the interface.
                if let Ok(handle) = unsafe { self.device.CreatePipelineLibrary(&input) } {
                    return Some(Shard { handle, _input: input, keys, dirty: false, full: false });
                }
                tracing::debug!(index, "pipeline library: driver rejected a snapshot");
            }
        }
        // SAFETY: empty input creates an empty library.
        match unsafe { self.device.CreatePipelineLibrary(&[]) } {
            Ok(handle) => Some(Shard { handle, _input: Vec::new(), keys: Vec::new(), dirty: false, full: false }),
            Err(error) => {
                if index == 0 {
                    tracing::warn!(%error, "pipeline library: could not create a shard");
                }
                None
            }
        }
    }
}

fn split_snapshot(mut bytes: Vec<u8>) -> Option<(Vec<Key>, Vec<u8>)> {
    let header = bytes.get(..PREFIX)?;
    if &header[..TAG.len()] != TAG {
        return None;
    }
    let count = u32::from_le_bytes(header[TAG.len()..].try_into().ok()?) as usize;
    if count == 0 || count > MAX_KEYS {
        return None;
    }
    let offset = PREFIX + count * size_of::<Key>();
    if bytes.len() <= offset || bytes.len() - offset > MAX_BYTES {
        return None;
    }
    let mut keys = Vec::with_capacity(count);
    for key in bytes[PREFIX..offset].chunks_exact(size_of::<Key>()) {
        let key = key.try_into().ok()?;
        if keys.last().is_some_and(|last| last >= &key) {
            return None;
        }
        keys.push(key);
    }
    let payload = bytes.split_off(offset);
    Some((keys, payload))
}

fn key_name(name: &str) -> [u16; 33] {
    let mut wide = [0; 33];
    for (slot, byte) in wide.iter_mut().zip(name.bytes()) {
        *slot = u16::from(byte);
    }
    wide
}

/// The caller holds the entire descriptor and the data it references for
/// the duration of the call. A shard being saved yields a cache miss.
pub(super) unsafe fn load(name: &str, desc: PipelineDesc<'_>) -> Result<ID3D12PipelineState> {
    let get = || {
        let key = super::blobs::parse_hex(name)?;
        let shard = LIBRARY.get()?.shard(key)?.try_lock().ok()?;
        shard.keys.binary_search(&key).ok()?;
        Some(shard)
    };
    let shard = get().ok_or_else(|| Error::from_hresult(E_FAIL))?;
    let _call = super::blobs::call("load library", name);
    let name = key_name(name);
    let name = PCWSTR(name.as_ptr());
    // SAFETY: the descriptor is live, the name is terminated, and the
    // shard lock serializes calls on a particular library.
    unsafe {
        match desc {
            PipelineDesc::Graphics(_, desc) => shard.handle.LoadGraphicsPipeline(name, desc),
            PipelineDesc::Compute(_, desc) => shard.handle.LoadComputePipeline(name, desc),
            PipelineDesc::Stream(_, desc) => shard.handle.LoadPipeline(name, desc),
        }
    }
}

pub(super) fn store(name: &str, pipeline: &ID3D12PipelineState) {
    let Some((library, key)) = LIBRARY.get().zip(super::blobs::parse_hex(name)) else { return };
    let Some(shard) = library.shard(key) else { return };
    let Ok(mut shard) = shard.try_lock() else { return };
    if shard.full || shard.keys.len() == MAX_KEYS {
        return;
    }
    let Err(index) = shard.keys.binary_search(&key) else { return };
    let name = key_name(name);
    // SAFETY: the library and pipeline are on the selected host device.
    if unsafe { shard.handle.StorePipeline(PCWSTR(name.as_ptr()), pipeline) }.is_ok() {
        shard.keys.insert(index, key);
        shard.dirty = true;
        DIRTY.store(true, Relaxed);
    }
}

pub(super) fn pending() -> bool {
    DIRTY.load(Relaxed)
}

/// Called on the existing background cache writer. None of the recording
/// threads waits on this work. Replacement leaves the prior snapshot
/// readable if writing is interrupted.
pub(super) fn flush() {
    let Some(library) = LIBRARY.get() else { return };
    if !DIRTY.swap(false, Relaxed) {
        return;
    }
    for (index, slot) in library.shards.iter().enumerate() {
        let Some(Some(shard_lock)) = slot.get() else { continue };
        let Ok(mut shard) = shard_lock.try_lock() else {
            DIRTY.store(true, Relaxed);
            continue;
        };
        if !shard.dirty {
            continue;
        }
        // SAFETY: a live library with no concurrent loads or stores.
        let len = unsafe { shard.handle.GetSerializedSize() };
        if len == 0 || len > MAX_BYTES {
            shard.full = true;
            shard.dirty = false;
            continue;
        }
        let mut contents = Vec::with_capacity(PREFIX + shard.keys.len() * 16 + len);
        contents.extend_from_slice(TAG);
        contents.extend_from_slice(&(shard.keys.len() as u32).to_le_bytes());
        for key in &shard.keys {
            contents.extend_from_slice(key);
        }
        let offset = contents.len();
        contents.resize(offset + len, 0);
        // SAFETY: the destination has the library's serialized size.
        if let Err(error) = unsafe { shard.handle.Serialize(&mut contents[offset..]) } {
            tracing::warn!(%error, index, "pipeline library: serialization failed");
            shard.dirty = false;
            continue;
        }
        shard.dirty = false;
        drop(shard);
        if let Err(error) = write_snapshot(&library.path(index), &contents) {
            tracing::warn!(%error, index, "pipeline library: could not save a shard");
            shard_lock.lock().unwrap_or_else(|e| e.into_inner()).dirty = true;
            DIRTY.store(true, Relaxed);
        } else {
            tracing::debug!(index, bytes = len, "pipeline library: saved shard");
        }
    }
}

fn write_snapshot(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let directory = path.parent().expect("shard directory");
    std::fs::create_dir_all(directory)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new().create(true).truncate(true).write(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_snapshot_validates_index_before_exposing_driver_bytes() {
        let mut file = TAG.to_vec();
        file.extend_from_slice(&2u32.to_le_bytes());
        file.extend_from_slice(&[1; 16]);
        file.extend_from_slice(&[2; 16]);
        file.push(9);
        assert_eq!(split_snapshot(file.clone()), Some((vec![[1; 16], [2; 16]], vec![9])));
        assert!(split_snapshot(file[..file.len() - 1].to_vec()).is_none());
        file[PREFIX] = 3;
        assert!(split_snapshot(file).is_none());
    }
}
