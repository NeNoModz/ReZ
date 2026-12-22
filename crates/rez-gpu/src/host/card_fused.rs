//! Opt-in mode 2 compare with in-flight copy. No changes to the initial
//! hash or to synchronous readback. A given CardInflight always uses the
//! same counter: both allocation and compilation failures select the old
//! pair of passes before recording anything.

use super::{CARD_COMPARE_WIDE, Host, INFLIGHT_SLOT, Pool, compile, root_param_constants, root_param_descriptor, root_signature_from_params, transition};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{Error, Result, s};

pub(super) struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    counter: ID3D12Resource,
    // Retain the upload for the lifetime of CARD_WORK, including the
    // interval between first recording and first fence completion.
    zero: ID3D12Resource,
    initialized: bool,
}

fn pipeline(device: &ID3D12Device, root: &ID3D12RootSignature, source: &str) -> Result<ID3D12PipelineState> {
    let code = compile(source, s!("main"), s!("cs_5_1"))?;
    #[cfg(test)]
    println!("card {} compiled DXBC: {} bytes", if source.starts_with("#define REZ_CARD_FUSED") { "fused" } else if source == CARD_COMPARE_WIDE { "compare" } else { "fetch" }, code.len());
    // SAFETY: borrowed root and shader bytes remain live throughout creation.
    unsafe {
        device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(root),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        })
    }
}

fn make(device: &ID3D12Device) -> Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    let root = root_signature_from_params(device, &[
        root_param_constants(0, 8),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 0),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 1),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 2),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 3),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 4),
    ])?;
    let source = format!("#define REZ_CARD_FUSED 1\n#define SLOT_WORDS {}u\n{CARD_COMPARE_WIDE}", INFLIGHT_SLOT / 4);
    let pso = pipeline(device, &root, &source)?;
    Ok((root, pso))
}

impl Pass {
    pub(super) fn optional(host: &Host) -> Option<Self> {
        if !std::env::var("REZ_CARD_FUSED").is_ok_and(|s| s.trim() == "1") {
            return None;
        }
        match Self::new(host) {
            Ok(pass) => {
                tracing::info!("in-flight card copies: fused compare and fetch, GPU ticket counter");
                Some(pass)
            }
            Err(error) => {
                tracing::warn!(%error, "fused card copies unavailable, retaining separate compare and fetch");
                None
            }
        }
    }

    fn new(host: &Host) -> Result<Self> {
        let (root, pso) = make(&host.device)?;
        let counter = host.uav_buffer(Pool::Copies, 4).ok_or_else(Error::empty)?;
        let (zero, ptr) = host.upload_buffer(Pool::Upload, 4).ok_or_else(Error::empty)?;
        // SAFETY: four newly allocated mapped upload bytes.
        unsafe { ptr.cast::<u32>().write_unaligned(0) };
        Ok(Self { root, pso, counter, zero, initialized: false })
    }

    pub(super) fn bind(&mut self, list: &ID3D12GraphicsCommandList, table: &ID3D12Resource, fetched: &ID3D12Resource) {
        // SAFETY: the submission lock serializes first use. Flight ordering
        // (meet plus the opening global UAV barrier) is the same as for the
        // previous mapped counter. No CPU code consumes counter word zero.
        unsafe {
            if !self.initialized {
                list.ResourceBarrier(&[transition(&self.counter, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST)]);
                list.CopyBufferRegion(&self.counter, 0, &self.zero, 0, 4);
                list.ResourceBarrier(&[transition(&self.counter, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
                self.initialized = true;
            }
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(&self.pso);
            list.SetComputeRootUnorderedAccessView(4, table.GetGPUVirtualAddress());
            list.SetComputeRootUnorderedAccessView(5, fetched.GetGPUVirtualAddress());
            list.SetComputeRootUnorderedAccessView(6, self.counter.GetGPUVirtualAddress());
        }
    }
}

#[cfg(test)]
#[path = "card_fused_warp.rs"]
mod warp;
