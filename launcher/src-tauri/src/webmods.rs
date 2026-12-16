//! Local management of mods from previous installations. The catalog is retired.

use std::path::{Path, PathBuf};
use serde::Serialize;

#[derive(Serialize)]
pub struct Entry {
    pub id: String,
}

#[derive(Serialize)]
pub struct List {
    pub mods: Vec<Entry>,
    pub offline: bool,
}

#[derive(Serialize, Default)]
pub struct Installed {
    pub id: String,
    pub tag: String,
    pub folder: String,
}

pub fn safe_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |p: &str| !p.is_empty() && p.len() <= 100 && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if ok(a) && ok(b) && a != "." && b != "." && !a.starts_with('.') && !b.starts_with('.'))
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

pub async fn list(_client: &reqwest::Client, _store: &Path) -> Result<List, String> {
    Ok(List { mods: Vec::new(), offline: true })
}

fn mod_dir(store: &Path, id: &str) -> PathBuf {
    store.join("webmods").join(id)
}

/// What is downloaded of each mod: its folder and release tag.
pub fn installed(store: &Path) -> Vec<Installed> {
    let Ok(dir) = std::fs::read_dir(store.join("webmods")) else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let tag = std::fs::read_to_string(e.path().join("TAG.txt")).ok()?.trim().to_string();
            safe_id(&id).then(|| Installed { id, tag, folder: e.path().display().to_string() })
        })
        .collect()
}

pub fn folder(store: &Path, id: &str) -> Result<PathBuf, String> {
    if !safe_id(id) {
        return Err("invalid mod".into());
    }
    let d = mod_dir(store, id);
    d.is_dir().then_some(d).ok_or_else(|| "not downloaded".into())
}

pub fn remove(store: &Path, id: &str) -> Result<(), String> {
    let d = folder(store, id)?;
    std::fs::remove_dir_all(d).map_err(|e| e.to_string())
}

pub async fn download(_client: &reqwest::Client, _store: &Path, _entry: &Entry) -> Result<Installed, String> {
    Err("External mod downloads are unavailable".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_paths_outside_the_local_mod_store() {
        for id in ["", ".", "..", "../x", "a/b", r"a\b", "C:"] {
            assert!(folder(Path::new("."), id).is_err());
        }
        assert!(safe_id("mod_1-2"));
    }
}
