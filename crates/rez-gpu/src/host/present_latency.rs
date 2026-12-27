//! Optional DXGI pacing for the native flip-model swap chain.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows::Win32::Foundation::{E_FAIL, HANDLE, HWND};
use windows::Win32::Graphics::Direct3D12::ID3D12CommandQueue;
use windows::Win32::Graphics::Dxgi::{
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, IDXGIFactory2,
    IDXGISwapChain3,
};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::core::{Error, Interface, Result};

pub(super) fn requested() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| rez_core::switches::var("REZ_WAITABLE_SWAP_CHAIN").as_deref() == Some("1"))
}

pub(super) struct Latency {
    event: Arc<OwnedHandle>,
    last_requested: u32,
}

impl Latency {
    pub(super) fn make(
        factory: &IDXGIFactory2,
        queue: &ID3D12CommandQueue,
        hwnd: HWND,
        mut desc: DXGI_SWAP_CHAIN_DESC1,
    ) -> Result<(IDXGISwapChain3, Self, u32)> {
        desc.Flags |= DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32;
        // SAFETY: the caller uses its live window and native factory/queue.
        unsafe {
            let chain = factory.CreateSwapChainForHwnd(queue, hwnd, &desc, None, None)?
                .cast::<IDXGISwapChain3>()?;
            let event = chain.GetFrameLatencyWaitableObject();
            if event.is_invalid() {
                return Err(Error::from_hresult(E_FAIL));
            }
            // GetFrameLatencyWaitableObject transfers a handle to close.
            let event = Arc::new(OwnedHandle::from_raw_handle(event.0));
            let last_requested = 1;
            chain.SetMaximumFrameLatency(last_requested)?;
            Ok((chain, Self { event, last_requested }, desc.Flags))
        }
    }

    pub(super) fn refresh(&mut self, chain: &IDXGISwapChain3, generates_frames: bool) {
        let wanted = if generates_frames { 2 } else { 1 };
        if wanted == self.last_requested {
            return;
        }
        self.last_requested = wanted;
        // SAFETY: a live chain created with the waitable-object flag.
        match unsafe { chain.SetMaximumFrameLatency(wanted) } {
            Ok(()) => tracing::info!(max_latency = wanted, "swap chain: set frame latency"),
            Err(error) => tracing::warn!(%error, max_latency = wanted, "swap chain: could not change frame latency"),
        }
    }

    pub(super) fn event(&self) -> Arc<OwnedHandle> {
        Arc::clone(&self.event)
    }
}

/// Spend only the remaining part of an existing frame-event wait and
/// leave a margin for scheduler wake-up. The software clock still owns
/// the title's result and deadline.
pub(super) fn wait(event: &OwnedHandle, remaining: Duration) {
    let ms = remaining.saturating_sub(Duration::from_millis(1)).as_millis()
        .min(20) as u32;
    if ms == 0 {
        return;
    }
    // SAFETY: the owned waitable handle is live throughout the wait.
    unsafe { WaitForSingleObject(HANDLE(event.as_raw_handle()), ms) };
}
