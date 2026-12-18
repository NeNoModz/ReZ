//! Read only the renderer's original-container journal; export five profiled
//! hashes. No game launch, cache changes, network access or graphics settings.
use std::{collections::BTreeMap, fs, io::{self, Read}, path::{Path, PathBuf}};

const TARGETS: &[&str] = &[
    "39f0e9aeb156a61c", "5cf00dc39042edaf", "f8425d3c03df62a0",
    "48e74d16cbfa45e3", "b37565055f2f7d3b",
];
const MAX_RECORD: usize = 64 << 20;
type Found = BTreeMap<String, Vec<u8>>;

fn scan(mut input: impl Read, targets: &[&str]) -> io::Result<(Found, u64, bool)> {
    let mut tag = [0; 8];
    input.read_exact(&mut tag)?;
    if &tag != b"VICPSHD1" { return Err(io::Error::other("Not a REZ created-shaders.bin journal")); }
    let mut found = Found::new();
    let mut records = 0;
    loop {
        let mut length = [0; 4];
        if input.read(&mut length[..1])? == 0 { return Ok((found, records, false)); }
        if let Err(error) = input.read_exact(&mut length[1..]) {
            if error.kind() == io::ErrorKind::UnexpectedEof { return Ok((found, records, true)); }
            return Err(error);
        }
        let length = u32::from_le_bytes(length) as usize;
        if length > MAX_RECORD { return Err(io::Error::other("Journal record exceeds 64 MiB; no export written")); }
        let mut body = vec![0; length];
        if let Err(error) = input.read_exact(&mut body) {
            if error.kind() == io::ErrorKind::UnexpectedEof { return Ok((found, records, true)); }
            return Err(error);
        }
        records += 1;
        let hash = blake3::hash(&body).to_hex();
        let short = &hash[..16];
        if targets.contains(&short) {
            if body.len() < 32 || &body[..4] != b"DXBC"
                || u32::from_le_bytes(body[24..28].try_into().unwrap()) as usize != body.len() {
                return Err(io::Error::other("Matched shader has an invalid container header"));
            }
            // The renderer resolves duplicate short hashes to the last
            // complete journal record too. Never export a partial tail.
            found.insert(short.to_string(), body);
        }
    }
}

fn export(source: &Path, out: &Path, targets: &[&str]) -> Result<(), String> {
    if out.exists() { return Err("Output already exists; use a new output folder".into()); }
    let input = fs::File::open(source).map_err(|e| format!("Cannot open shader journal: {e}"))?;
    let (found, records, torn) = scan(io::BufReader::new(input), targets).map_err(|e| e.to_string())?;
    if found.is_empty() { return Err("None of the five profiled shaders were found. Choose the cache used by the test run.".into()); }
    fs::create_dir(out).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for (short, bytes) in &found {
        let name = format!("{short}.dxbc");
        fs::write(out.join(&name), bytes).map_err(|e| e.to_string())?;
        files.push(format!("{{\"file\":\"{name}\",\"bytes\":{},\"blake3\":\"{}\"}}", bytes.len(), blake3::hash(bytes).to_hex()));
    }
    let missing: Vec<_> = targets.iter().filter(|h| !found.contains_key(**h)).map(|h| format!("\"{h}\"")).collect();
    let manifest = format!("{{\"format\":1,\"completeRecordsScanned\":{records},\"ignoredIncompleteTail\":{torn},\"files\":[{}],\"missing\":[{}]}}\n", files.join(","), missing.join(","));
    fs::write(out.join("manifest.json"), manifest).map_err(|e| e.to_string())?;
    println!("EXPORTED {} of {} profiled shader containers; scanned {records} complete records; incomplete tail ignored={torn}", found.len(), targets.len());
    Ok(())
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 || args[0] != "--source" || args[2] != "--out" {
        eprintln!("Usage: rez-hot-shader-export --source <created-shaders.bin> --out <new folder>");
        std::process::exit(2);
    }
    if let Err(error) = export(&PathBuf::from(&args[1]), &PathBuf::from(&args[3]), TARGETS) {
        eprintln!("{error}"); std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shader(value: u8) -> Vec<u8> {
        let mut b = vec![value; 80]; b[..4].copy_from_slice(b"DXBC");
        b[24..28].copy_from_slice(&80u32.to_le_bytes()); b
    }
    fn record(journal: &mut Vec<u8>, body: &[u8]) {
        journal.extend_from_slice(&(body.len() as u32).to_le_bytes()); journal.extend_from_slice(body);
    }
    #[test]
    fn selects_only_requested_exact_containers_and_accepts_every_truncated_tail() {
        let a = shader(1); let b = shader(2);
        let hash = blake3::hash(&a).to_hex()[..16].to_string();
        let mut prefix = b"VICPSHD1".to_vec(); record(&mut prefix, &a);
        let mut second = Vec::new(); record(&mut second, &b);
        for end in 0..=second.len() {
            let mut data = prefix.clone(); data.extend_from_slice(&second[..end]);
            let (found, count, torn) = scan(&data[..], &[&hash]).unwrap();
            assert_eq!(found.len(), 1); assert_eq!(found[&hash], a);
            assert_eq!(count, if end == second.len() { 2 } else { 1 });
            assert_eq!(torn, end > 0 && end < second.len());
        }
    }
    #[test]
    fn rejects_wrong_format_and_unbounded_record_lengths() {
        assert!(scan(&b"notcache"[..], TARGETS).is_err());
        let mut bytes = b"VICPSHD1".to_vec(); bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(scan(&bytes[..], TARGETS).is_err());
    }
    #[test]
    fn successful_export_writes_only_the_selected_original_and_leaves_the_journal_exact() {
        let root = std::env::temp_dir().join(format!("rez-export-success-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let a = shader(3); let b = shader(4);
        let hash = blake3::hash(&a).to_hex()[..16].to_string();
        let mut journal = b"VICPSHD1".to_vec(); record(&mut journal, &b); record(&mut journal, &a);
        let source = root.join("journal.bin"); fs::write(&source, &journal).unwrap();
        let out = root.join("selected"); export(&source, &out, &[&hash]).unwrap();
        assert_eq!(fs::read(out.join(format!("{hash}.dxbc"))).unwrap(), a);
        assert_eq!(fs::read(&source).unwrap(), journal);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
        assert!(fs::read_to_string(out.join("manifest.json")).unwrap().contains("\"missing\":[]"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn export_does_not_modify_source_or_overwrite_an_existing_destination() {
        let root = std::env::temp_dir().join(format!("rez-export-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.bin"); let data = b"VICPSHD1";
        fs::write(&source, data).unwrap();
        let out = root.join("existing"); fs::create_dir(&out).unwrap();
        assert!(export(&source, &out, TARGETS).is_err());
        assert!(export(&source, &root.join("empty-result"), TARGETS).is_err());
        assert!(!root.join("empty-result").exists());
        assert_eq!(fs::read(&source).unwrap(), data);
        fs::remove_dir_all(root).unwrap();
    }
}
