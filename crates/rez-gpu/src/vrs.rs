//! A read-only Tier 2 rate image for eligible raster lighting draws.
//! The image is uploaded before gameplay and used only after its fence
//! signals. Each draw restores the command list's default shading rate.

use std::mem::ManuallyDrop;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8_UINT, DXGI_SAMPLE_DESC};
use windows::core::Interface;

use crate::host::{Host, transition};

const SWITCH: &str = "REZ_LIGHTING_VRS";
const MAX_EXTENT: [u32; 2] = [7680, 4320];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Off,
    Verify,
    Balanced,
    Performance,
}

impl Mode {
    fn read(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("1x1") => Self::Verify,
            Some("balanced") => Self::Balanced,
            Some("performance") => Self::Performance,
            _ => Self::Off,
        }
    }

    fn rate(self) -> D3D12_SHADING_RATE {
        match self {
            Self::Balanced => D3D12_SHADING_RATE_1X2,
            Self::Performance => D3D12_SHADING_RATE_2X2,
            Self::Off | Self::Verify => D3D12_SHADING_RATE_1X1,
        }
    }
}

fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| Mode::read(rez_core::switches::var(SWITCH).as_deref()))
}

/// Needed before title work starts so deferred recordings carry the
/// scope even when the GPU profiler is disabled.
pub fn tracks_phases() -> bool {
    mode() != Mode::Off
}

static STATE: OnceLock<State> = OnceLock::new();
static DRAWS: AtomicU64 = AtomicU64::new(0);

struct State {
    tile: Option<u32>,
    image: Option<Image>,
}

struct Image {
    texture: ID3D12Resource,
    fence: ID3D12Fence,
    ready: AtomicBool,
    // Keep the initialization submission alive even if the first frame
    // races it or the process ends before the copy fence signals.
    _upload: ID3D12Resource,
    _list: ID3D12GraphicsCommandList,
    _allocator: ID3D12CommandAllocator,
}

fn tier2_tile(device: &ID3D12Device) -> Option<u32> {
    let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS6::default();
    // SAFETY: the queried feature accepts this output structure and size.
    unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS6, (&raw mut options).cast(), size_of_val(&options) as u32)
    }.ok()?;
    let tile = options.ShadingRateImageTileSize;
    (options.VariableShadingRateTier.0 >= D3D12_VARIABLE_SHADING_RATE_TIER_2.0 && matches!(tile, 8 | 16 | 32)).then_some(tile)
}

pub(crate) fn initialize(host: &Host) {
    STATE.get_or_init(|| {
        let tile = tier2_tile(&host.device);
        let mode = mode();
        let image = if mode == Mode::Off {
            None
        } else {
            tile.and_then(|tile| match Image::make(host, tile, mode.rate()) {
                Ok(image) => Some(image),
                Err(error) => {
                    tracing::warn!(%error, "lighting VRS: rate image unavailable");
                    None
                }
            })
        };
        tracing::info!(?mode, tile_size = tile, active = image.is_some(), "lighting VRS: hardware and selected mode");
        State { tile, image }
    });
}

impl Image {
    fn make(host: &Host, tile: u32, rate: D3D12_SHADING_RATE) -> windows::core::Result<Self> {
        let [width, height] = MAX_EXTENT.map(|extent| extent.div_ceil(tile));
        let pitch = width.next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        let size = u64::from(pitch) * u64::from(height);
        let (upload, bytes) = host.upload_buffer(crate::hostmem::Pool::Upload, size)
            .ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY))?;
        let resource_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(width), Height: height, DepthOrArraySize: 1, MipLevels: 1,
            Format: DXGI_FORMAT_R8_UINT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            ..Default::default()
        };
        // SAFETY: plain resource and list creation. The rate enumerant is
        // the R8_UINT encoding used by the Tier 2 shading rate image.
        unsafe {
            std::ptr::write_bytes(bytes, rate.0 as u8, size as usize);
            let mut texture: Option<ID3D12Resource> = None;
            host.device.CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                D3D12_HEAP_FLAG_NONE, &resource_desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut texture,
            )?;
            let texture = texture.ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
            let allocator = host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList =
                host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(std::mem::transmute_copy(&upload))),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R8_UINT, Width: width, Height: height, Depth: 1, RowPitch: pitch },
                } },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(std::mem::transmute_copy(&texture))),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            list.ResourceBarrier(&[transition(&texture, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_SHADING_RATE_SOURCE)]);
            list.Close()?;
            let fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            if let Err(error) = host.run_own(&list, &fence, 1) {
                // The queue may already own the upload and its destination.
                crate::host::fail(format_args!("lighting VRS: upload submission could not be tracked ({error})"));
            }
            Ok(Self { texture, fence, ready: AtomicBool::new(false), _upload: upload, _list: list, _allocator: allocator })
        }
    }

    fn ready(&self) -> bool {
        if self.ready.load(Relaxed) {
            return true;
        }
        // SAFETY: the immutable image's own completion fence. The device
        // removed sentinel is not a successful completion.
        let completed = unsafe { self.fence.GetCompletedValue() };
        if completed == 1 {
            self.ready.store(true, Relaxed);
            return true;
        }
        false
    }
}

pub(crate) fn active() -> bool {
    STATE.get().and_then(|state| state.image.as_ref()).is_some()
}

pub(crate) fn draws() -> u64 {
    DRAWS.load(Relaxed)
}

pub fn status() -> String {
    let Some(state) = STATE.get() else { return String::new() };
    match state.tile {
        None => "This adapter has no Tier 2 shading rate image support.".into(),
        Some(_) if mode() == Mode::Off => "Off for this session.".into(),
        Some(_) if state.image.is_none() => "The rate image could not be created.".into(),
        Some(tile) => format!("{mode:?} · {tile} px tiles · {} lighting draws using the image.", draws(), mode = mode()),
    }
}

pub(crate) struct DrawRate(ID3D12GraphicsCommandList5);

impl DrawRate {
    pub(crate) fn begin(list: &ID3D12GraphicsCommandList) -> Option<Self> {
        let image = STATE.get()?.image.as_ref()?;
        if !image.ready() {
            return None;
        }
        let list = list.cast::<ID3D12GraphicsCommandList5>().ok()?;
        let combiners = [D3D12_SHADING_RATE_COMBINER_PASSTHROUGH, D3D12_SHADING_RATE_COMBINER_OVERRIDE];
        // SAFETY: a graphics draw is about to record to this open list.
        // The immutable image is in SHADING_RATE_SOURCE after its upload.
        unsafe {
            list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, Some(combiners.as_ptr()));
            list.RSSetShadingRateImage(&image.texture);
        }
        DRAWS.fetch_add(1, Relaxed);
        Some(Self(list))
    }
}

impl Drop for DrawRate {
    fn drop(&mut self) {
        // SAFETY: the caller keeps the list recording across the draw.
        unsafe {
            self.0.RSSetShadingRateImage(None::<&ID3D12Resource>);
            self.0.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_use_the_tier2_image_encoding() {
        assert_eq!(Mode::read(None), Mode::Off);
        assert_eq!(Mode::read(Some("other")), Mode::Off);
        assert_eq!(Mode::read(Some("1x1")).rate(), D3D12_SHADING_RATE_1X1);
        assert_eq!(Mode::read(Some("balanced")).rate(), D3D12_SHADING_RATE_1X2);
        assert_eq!(Mode::read(Some("performance")).rate(), D3D12_SHADING_RATE_2X2);
    }
}
