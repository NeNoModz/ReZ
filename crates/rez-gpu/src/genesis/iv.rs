//! Genesis IV switches are fixed before the first recording.
use std::sync::OnceLock;

const COMMANDS: u8 = 1;
const RT: u8 = 2;

fn mask(disabled: &str) -> u8 {
    let mut active = COMMANDS | RT;
    for name in disabled.split(',').map(str::trim) {
        match name.to_ascii_lowercase().as_str() {
            "" | "shader" => {}
            "commands" => active &= !COMMANDS,
            "rt" => active &= !RT,
            _ => return 0,
        }
    }
    active
}

fn enabled(bit: u8) -> bool {
    static ACTIVE: OnceLock<u8> = OnceLock::new();
    cfg!(feature = "genesis-iv")
        && *ACTIVE.get_or_init(|| mask(&std::env::var("REZ_G4_DISABLE").unwrap_or_default())) & bit
            != 0
}

pub(crate) fn commands() -> bool {
    enabled(COMMANDS)
}

pub(crate) fn rt() -> bool {
    enabled(RT)
}

#[test]
fn independent_controls() {
    assert_eq!(mask(""), COMMANDS | RT);
    assert_eq!(mask("rt, shader"), COMMANDS);
    assert_eq!(mask("Commands"), RT);
    assert_eq!(mask("all"), 0);
    assert_eq!(mask("unknown"), 0);
}
