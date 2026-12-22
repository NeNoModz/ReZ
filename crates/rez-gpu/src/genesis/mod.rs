//! Genesis is a separate build of the renderer. The feature is fixed for the
//! entire process: a recorded list cannot land under a different set of rules.
pub(crate) mod cpu;
pub(crate) mod iii;
pub(crate) mod iv;
pub(crate) mod gpu;
pub(crate) mod memory;
pub(crate) mod pacing;
pub(crate) mod planning;

#[inline(always)]
pub(crate) const fn enabled() -> bool {
    cfg!(feature = "genesis")
}

#[inline(always)]
pub(crate) const fn memory_enabled() -> bool {
    enabled()
}
