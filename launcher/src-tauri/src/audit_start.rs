//! Read-only launch plans for the performance buttons. Reuse the GUI's
//! settings mapping, hardware filtering and cache selection verbatim.
use super::*;

#[derive(Serialize)]
pub struct AuditPlan {
    pub config_path: PathBuf,
    pub shell: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
    pub remove_environment: Vec<String>,
    pub summary: String,
    pub warnings: Vec<String>,
}

pub fn plan(root: &Path, override_config: Option<&Path>) -> Result<AuditPlan, String> {
    let root = std::path::absolute(root).map_err(|e| e.to_string())?;
    let path = override_config.map(Path::to_path_buf).map_or_else(config_file, Ok)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Cannot read saved launcher settings at {}: {e}. Open the launcher and save your choices first.", path.display()))?;
    let config: Config = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Invalid launcher settings at {}: {e}", path.display()))?;
    let config = normalize_config(config);
    if !game_ok(&config.game_dir) { return Err("The launcher's saved game folder is unavailable. Choose it in the launcher first.".into()); }
    let shell = pwsh().ok_or_else(|| RUNNER_MISSING.to_string())?;
    from_config(&root, config, path, shell)
}

fn from_config(root: &Path, mut config: Config, path: PathBuf, shell: PathBuf) -> Result<AuditPlan, String> {
    // This update's engine is V2.4-compatible regardless of the copied
    // version folder's label or the launcher's previously selected tag.
    let tag = "v2.4.0-perf.audit";
    let script = root.join("scripts/PLAY_AMD.ps1");
    if !root.join("rez-engine.exe").is_file() || !script.is_file() {
        return Err("The test folder must contain rez-engine.exe and scripts/PLAY_AMD.ps1".into());
    }
    let source = start_source(root).map_err(|e| e.to_string())?;
    let own = self_contained(tag, root, &source);
    config.skip_preparation = false; // The V2.4 GUI makes the same adjustment.
    let mut arguments = vec![
        "-NoProfile".into(), "-ExecutionPolicy".into(), "Bypass".into(),
        "-File".into(), script.display().to_string(),
        "-Executable".into(), root.join("rez-engine.exe").display().to_string(),
        "-GameDirectory".into(), config.game_dir.clone(),
        "-PerformanceProfile".into(), "portable".into(),
        "-TextureRoomPercent".into(), config.texture_room.clamp(50, 97).to_string(),
        "-TextureTargetReserveMB".into(), config.texture_reserve_mb.min(8192).to_string(),
        "-NoConsole".into(),
    ];
    arguments.extend(mode_args(&config, tag, &source).0);
    arguments.extend(cachesize::cache_args(&private_dir()?, &source));
    let mut environment = engine_env(&config, tag, root, &source, own, &mut arguments);
    if own { environment.extend(own_start_env(config.skip_intro, |k| std::env::var(k).ok())); }
    environment.push(("NoDefaultCurrentDirectoryInExePath".into(), "1".into()));
    environment.extend(experimental_env(&config.experimental));
    // A copied CPU-Complete launcher can contain switches absent from this
    // different audit engine. Preserve its choices, but never claim they run.
    let binary = std::fs::read(root.join("rez-engine.exe")).map_err(|e| e.to_string())?;
    let unsupported: Vec<_> = config.experimental.iter().filter(|(key, enabled)|
        **enabled && !binary.windows(key.len()).any(|w| w == key.as_bytes()))
        .map(|(key, _)| key.as_str()).collect();
    let warnings = if unsupported.is_empty() { Vec::new() } else {
        vec![format!("Saved CPU-Complete switches absent from this audit engine: {}. They require the CPU-Complete engine; these test buttons do not add their implementation.", unsupported.join(", "))]
    };
    let summary = format!("Launcher settings: frame generator={}, picture={}, F10 choices={}, VRAM={}, RT={}",
        if config.frame_generator.is_empty() { "game menu" } else { &config.frame_generator },
        if config.own_picture.is_empty() { "game menu" } else { &config.own_picture },
        config.f10.len(), if config.vram_manual { "manual" } else { "auto" },
        if !config.rt_chosen { "game menu" } else if config.ray_tracing { "on" } else { "off" });
    Ok(AuditPlan { config_path: path, shell, arguments, environment,
        remove_environment: if own { vec!["REZ_BCPACK_TABLES".into()] } else { Vec::new() }, summary, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_plan_rejects_missing_and_invalid_profiles_instead_of_using_defaults() {
        let root = std::env::temp_dir().join(format!("rez-audit-invalid-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("config.json");
        assert!(plan(&root, Some(&path)).err().unwrap().contains("Cannot read saved launcher settings"));
        std::fs::write(&path, b"invalid json").unwrap();
        assert!(plan(&root, Some(&path)).err().unwrap().contains("Invalid launcher settings"));
        assert_eq!(std::fs::read(&path).unwrap(), b"invalid json");
        std::fs::write(&path, b"{}").unwrap();
        assert!(plan(&root, Some(&path)).err().unwrap().contains("saved game folder is unavailable"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn audit_plan_reuses_the_gui_environment_and_targets_the_test_copy() {
        let root = std::env::temp_dir().join(format!("rez-audit-plan-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("rez-engine.exe"), b"fixture").unwrap();
        std::fs::write(root.join("scripts/PLAY_AMD.ps1"), include_str!("../../../scripts/PLAY_AMD.ps1")).unwrap();
        std::fs::write(root.join("scripts/ENV_AMD.ps1"), include_str!("../../../scripts/ENV_AMD.ps1")).unwrap();
        let source = start_source(&root).unwrap();
        for fg in ["xess", "fsr", "off"] {
            let c = Config { frame_generator: fg.into(), gpu_vendor: "AMD".into(), hdr_off: true,
                experimental: BTreeMap::from([("REZ_COMMAND_PACK".into(), true)]),
                rt_chosen: true, ray_tracing: false, owned_addons: true,
                f10: BTreeMap::from([("resolution".into(), "2560x1440".into()),
                    ("upscaler".into(), "xess".into()), ("upscaler_mode".into(), "balanced".into()),
                    ("motion_blur".into(), "off".into())]), ..Config::default() };
            let plan = from_config(&root, c.clone(), "fixture.json".into(), "pwsh.exe".into()).unwrap();
            let mut args = plan.arguments.clone();
            let expected = engine_env(&c, "v2.4.0-perf.audit", &root, &source, true, &mut args);
            for pair in expected { assert!(plan.environment.contains(&pair)); }
            assert!(plan.environment.contains(&("REZ_COMMAND_PACK".into(), "1".into())));
            assert!(plan.warnings.iter().any(|w| w.contains("REZ_COMMAND_PACK")));
            assert!(plan.arguments.windows(2).any(|p| p[0] == "-Executable" && p[1] == root.join("rez-engine.exe").display().to_string()));
            assert!(plan.environment.iter().any(|(k, v)| k == "REZ_F10_START" && v.contains("upscaler_mode=balanced")));
            assert!(plan.environment.iter().any(|(k, v)| k == "REZ_LAUNCHER_SWITCHES" && v.contains("RESOLUTION=2560x1440")));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
