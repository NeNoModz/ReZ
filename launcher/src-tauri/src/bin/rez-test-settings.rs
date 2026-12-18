use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut root = None;
    let mut config = None;
    while let Some(key) = args.next() {
        match key.to_str() {
            Some("--root") => root = args.next().map(PathBuf::from),
            Some("--config") => config = args.next().map(PathBuf::from),
            _ => { eprintln!("Usage: rez-test-settings --root <test folder> [--config <launcher config.json>]"); std::process::exit(2); }
        }
    }
    let result = root.ok_or_else(|| "Missing --root".to_string())
        .and_then(|root| launcher_lib::audit_start::plan(&root, config.as_deref()));
    match result {
        Ok(plan) => println!("{}", serde_json::to_string(&plan).unwrap()),
        Err(error) => { eprintln!("{error}"); std::process::exit(1); }
    }
}
