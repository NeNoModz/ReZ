//! Default-off CPU bookkeeping experiment. Does not select rendering or pacing policies.
use std::sync::OnceLock;

#[derive(Clone, Copy)]
struct Config {
    resource_set: bool,
    refresh_cache: bool,
    owner_index: bool,
    flight_filter: bool,
}

fn selected(master: bool, value: Option<&str>) -> bool {
    match value {
        Some("0") => false,
        Some("1") => true,
        _ => master,
    }
}

fn config() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let master = std::env::var("REZ_CPU_EXPERIMENT").is_ok_and(|v| v == "1");
        Config {
            resource_set: selected(master, std::env::var("REZ_CPU_RESOURCE_SET").ok().as_deref()),
            refresh_cache: selected(master, std::env::var("REZ_CPU_REFRESH_CACHE").ok().as_deref()),
            owner_index: selected(master, std::env::var("REZ_CPU_OWNER_INDEX").ok().as_deref()),
            flight_filter: selected(master, std::env::var("REZ_CPU_FLIGHT_FILTER").ok().as_deref()),
        }
    })
}

pub(crate) fn resource_set() -> bool { config().resource_set }
pub(crate) fn refresh_cache() -> bool { config().refresh_cache }
pub(crate) fn owner_index() -> bool { config().owner_index }
pub(crate) fn flight_filter() -> bool { config().flight_filter }

/// Separate from the older CPU bundle: never enabled by its master switch.
/// Diagnostic builds keep the complete dependency metadata and counters.
pub(crate) fn flight_metadata() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_FLIGHT_METADATA").is_ok_and(|v| v == "1"))
}

// Each structural experiment is independent of both older master switches.
// Diagnostics retain baseline behavior; differential helpers test both paths.
pub(crate) fn journal_prune() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_JOURNAL_PRUNE").is_ok_and(|v| v == "1"))
}

pub(crate) fn descriptor_blocks() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_DESCRIPTOR_BLOCKS").is_ok_and(|v| v == "1"))
}

pub(crate) fn finals_prune() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_FINALS_PRUNE").is_ok_and(|v| v == "1"))
}

pub(crate) fn geometry_index() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_GEOMETRY_INDEX").is_ok_and(|v| v == "1"))
}

pub(crate) fn planner_index() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_PLANNER_INDEX").is_ok_and(|v| v == "1"))
}

pub(crate) fn relay_sparse() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_RELAY_SPARSE").is_ok_and(|v| v == "1"))
}

pub(crate) fn geometry_overlap() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_GEOMETRY_OVERLAP").is_ok_and(|v| v == "1"))
}

pub(crate) fn flight_snapshots() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_FLIGHT_SNAPSHOTS").is_ok_and(|v| v == "1"))
}

pub(crate) fn dependency_reverse() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_DEPENDENCY_REVERSE").is_ok_and(|v| v == "1"))
}

pub(crate) fn bracket_subset() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_BRACKET_SUBSET").is_ok_and(|v| v == "1"))
}

pub(crate) fn planner_early_exit() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_PLANNER_EARLY_EXIT").is_ok_and(|v| v == "1"))
}

pub(crate) fn journal_clean_summary() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_JOURNAL_CLEAN_SUMMARY").is_ok_and(|v| v == "1"))
}

pub(crate) fn journal_marker_batch() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_JOURNAL_MARKER_BATCH").is_ok_and(|v| v == "1"))
}

pub(crate) fn user_data_plan() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_USER_DATA_PLAN").is_ok_and(|v| v == "1"))
}

pub(crate) fn root_bind_ops() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_ROOT_BIND_OPS").is_ok_and(|v| v == "1"))
}

pub(crate) fn upload_index() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_UPLOAD_INDEX").is_ok_and(|v| v == "1"))
}

pub(crate) fn geometry_idle() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_GEOMETRY_IDLE").is_ok_and(|v| v == "1"))
}

pub(crate) fn resource_metadata() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_RESOURCE_METADATA").is_ok_and(|v| v == "1"))
}

pub(crate) fn command_pack() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_COMMAND_PACK").is_ok_and(|v| v == "1"))
}

pub(crate) fn pager_words() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_PAGER_WORDS").is_ok_and(|v| v == "1"))
}

pub(crate) fn rt_log_cache() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_RT_LOG_CACHE").is_ok_and(|v| v == "1"))
}

pub(crate) fn bookkeeping_math() -> bool {
    if cfg!(feature = "diagnostics") { return false; }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("REZ_BOOKKEEPING_MATH").is_ok_and(|v| v == "1"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_overrides_and_master_fallback() {
        for master in [false, true] {
            assert!(!selected(master, Some("0")));
            assert!(selected(master, Some("1")));
            for value in [None, Some(""), Some("typo")] {
                assert_eq!(selected(master, value), master);
            }
        }
    }
}
