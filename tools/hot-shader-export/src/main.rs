//! Read only the renderer's original-container journal; export five profiled
//! hashes. No game launch, cache changes, network access or graphics settings.
use std::{collections::BTreeMap, fs, io::{self, Read}, path::{Path, PathBuf}};

const PRIORITY: &str = "39f0e9aeb156a61c";
const TARGETS: &[&str] = &[
    PRIORITY, "5cf00dc39042edaf", "f8425d3c03df62a0",
    "48e74d16cbfa45e3", "b37565055f2f7d3b",
];
const MAX_RECORD: usize = 64 << 20;
type Found = BTreeMap<String, Vec<u8>>;

// Keep this tool standalone. Layouts follow rez-shader's dxbc.rs, dxil.rs
// and emit/container.rs. Missing metadata must never suppress an exact match.
fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..)?.get(..4)?.try_into().ok()?,
    ))
}

fn part<'a>(bytes: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = word(bytes, 28)? as usize;
    if count > 256 {
        return None;
    }
    for i in 0..count {
        let offset = word(bytes, 32 + i * 4)? as usize;
        if offset < 32 + count * 4 {
            return None;
        }
        let header = bytes.get(offset..)?;
        if header.get(..4)? == tag {
            return header.get(8..)?.get(..word(header, 4)? as usize);
        }
    }
    None
}

fn compute_threads(psv: &[u8]) -> Option<[u32; 3]> {
    let info = psv.get(4..)?.get(..word(psv, 0)? as usize)?;
    if *info.get(24)? != 5 {
        return None;
    }
    let threads = [word(info, 36)?, word(info, 40)?, word(info, 44)?];
    let total = threads.into_iter().try_fold(1u32, u32::checked_mul)?;
    (threads[2] <= 64 && (1..=1024).contains(&total)).then_some(threads)
}

fn metadata(bytes: &[u8]) -> Option<String> {
    let program = part(bytes, b"DXIL")?;
    let program = program.get(..(word(program, 4)? as usize).checked_mul(4)?)?;
    if program.get(8..12)? != b"DXIL" {
        return None;
    }
    let offset = (word(program, 16)? as usize).checked_add(8)?;
    let length = word(program, 20)? as usize;
    if offset < 24
        || !program
            .get(offset..)?
            .get(..length)?
            .starts_with(b"BC\xc0\xde")
    {
        return None;
    }
    let xdat = program.get(24..offset)?.starts_with(b"XDAT");
    let version = word(program, 0)?;
    let kind = version >> 16;
    let stage = [
        "pixel",
        "vertex",
        "geometry",
        "hull",
        "domain",
        "compute",
        "library",
        "rayGeneration",
        "intersection",
        "anyHit",
        "closestHit",
        "miss",
        "callable",
        "mesh",
        "amplification",
        "node",
    ]
    .get(kind as usize)
    .copied()
    .unwrap_or("unknown");
    let major = (version >> 4) & 15;
    let minor = version & 15;
    let threads = if kind == 5 {
        part(bytes, b"PSV0").and_then(compute_threads)
    } else {
        None
    };
    let threads = threads.map_or_else(|| "null".to_owned(), |v| format!("{v:?}"));
    Some(format!(
        r#"{{"stage":"{stage}","model":"{major}.{minor}","bitcodeBytes":{length},"xdat":{xdat},"computeThreads":{threads}}}"#
    ))
}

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
        let dxil = metadata(bytes).unwrap_or_else(|| "null".into());
        println!("{short} DXIL metadata: {dxil}");
        files.push(format!("{{\"file\":\"{name}\",\"bytes\":{},\"blake3\":\"{}\",\"dxil\":{dxil}}}", bytes.len(), blake3::hash(bytes).to_hex()));
    }
    if targets.contains(&PRIORITY) && !found.contains_key(PRIORITY) {
        println!("WARNING: The profiled compute shader {PRIORITY} is missing from this export. Check the cache selected for the profiled run.");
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
    fn compute() -> Vec<u8> {
        let mut b = vec![0; 140];
        b[..4].copy_from_slice(b"DXBC");
        b[40..44].copy_from_slice(b"DXIL");
        b[56..60].copy_from_slice(b"DXIL");
        b[72..80].copy_from_slice(b"XDATBC\xc0\xde");
        b[80..84].copy_from_slice(b"PSV0");
        for (at, value) in [
            (24, 140u32),
            (28, 2),
            (32, 40),
            (36, 80),
            (44, 32),
            (48, 0x50066),
            (52, 8),
            (64, 20),
            (68, 4),
            (84, 52),
            (88, 48),
            (116, 5),
            (128, 8),
            (132, 4),
            (136, 2),
        ] {
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        b
    }

    #[test]
    fn reads_original_dxil_and_declared_compute_dimensions() {
        let mut b = compute();
        assert_eq!(
            metadata(&b).unwrap(),
            r#"{"stage":"compute","model":"6.6","bitcodeBytes":4,"xdat":true,"computeThreads":[8, 4, 2]}"#
        );
        b[50] = 0;
        let pixel = metadata(&b).unwrap();
        assert!(pixel.contains(r#""stage":"pixel""#));
        assert!(pixel.contains(r#""computeThreads":null"#));
    }

    #[test]
    fn invalid_metadata_is_unavailable_without_losing_the_container() {
        for offset in [28, 32, 44, 52, 64, 68, 76] {
            let mut b = compute();
            b[offset..offset + 4].fill(255);
            assert_eq!(metadata(&b), None);
        }
        for offset in [36, 84, 88, 116, 128, 132, 136] {
            let mut b = compute();
            b[offset..offset + 4].fill(255);
            assert!(metadata(&b).unwrap().contains(r#""computeThreads":null"#));
        }
    }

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
        let a = compute(); let b = shader(4);
        let hash = blake3::hash(&a).to_hex()[..16].to_string();
        let mut journal = b"VICPSHD1".to_vec(); record(&mut journal, &b); record(&mut journal, &a);
        let source = root.join("journal.bin"); fs::write(&source, &journal).unwrap();
        let out = root.join("selected"); export(&source, &out, &[&hash, PRIORITY]).unwrap();
        assert_eq!(fs::read(out.join(format!("{hash}.dxbc"))).unwrap(), a);
        assert_eq!(fs::read(&source).unwrap(), journal);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
        let manifest = fs::read_to_string(out.join("manifest.json")).unwrap();
        assert!(manifest.contains(&format!("\"missing\":[\"{PRIORITY}\"]")));
        assert!(manifest.contains(&format!("\"dxil\":{}", metadata(&a).unwrap())));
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
