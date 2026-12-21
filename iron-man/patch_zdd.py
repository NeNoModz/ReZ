"""Adapt pinned vicerpf 0.6.0 to explicit loose ZDD inputs in archive mode."""
from pathlib import Path

def sub(src, old, new):
    if src.count(old)!=1: raise ValueError(old)
    return src.replace(old,new)

p=Path('src/modpack.rs')
s=p.read_text()
s=sub(s,'                check_raw(ctx, a, e, &bytes, &path, r);','''                if path.ends_with(".zdd") && bytes.starts_with(b"RSC8") {
                    let original = a.resource_location(&ctx.exe, e)?;
                    let (v, body) = write::rez_zdd(&original, &bytes)?;
                    let before = a.read(&ctx.exe, e)?;
                    let n = crate::model::drawables(&before, e.virt as usize)?.len();
                    let m = crate::model::drawables(body, v as usize)?;
                    ensure!(n > 0 && m.len() == n && m.iter().all(|d| !d.geometries.is_empty()),
                        "{path}: invalid drawable count or empty geometry");
                    eprintln!("REZ85 verified {path}: {n} drawables, virtual {v}, physical {}", body.len() as u64 - v);
                } else {
                    check_raw(ctx, a, e, &bytes, &path, r);
                }''')
s=sub(s,'            Some((_, bytes)) => bytes,','''            Some((path, bytes)) => {
                ensure!(!(path.ends_with(".zdd") && bytes.starts_with(b"RSC8")), "mixed edits to a loose ZDD");
                bytes
            },''')
s=sub(s,'        changes.push((path, write::Change { virt: None, name: e.name, hash32: e.hash32, ty: e.ty, bytes, raw: e.ty == Some(0) || r.stored }));','''        let virt = if path.ends_with(".zdd") && bytes.starts_with(b"RSC8") {
            Some(write::read_loose(&bytes)?.0)
        } else { None };
        changes.push((path, write::Change { virt, name: e.name, hash32: e.hash32, ty: e.ty, bytes, raw: e.ty == Some(0) || r.stored }));''')
p.write_text(s)
p=Path('core/src/write.rs')
s=p.read_text()
s=sub(s,'fn new_item(mut raw: RawValues, c: Change,','fn new_item(mut raw: RawValues, mut c: Change,')
s=sub(s,'    let size = c.bytes.len() as u64;','''    if c.virt.is_some() && c.bytes.starts_with(b"RSC8") && c.bytes.get(4)==Some(&0xb1) {
        let loc = &mut raw.iter_mut().find(|r| r.0 == COL_LOC_RSC).context("expected resource location")?.1;
        rez_unpack(loc, &mut c.bytes, c.virt)?;
    }
    let size = c.bytes.len() as u64;''')
s+="""

/// ReZ: only version B1 drawable dictionaries with a complete loose header.
pub fn rez_zdd<'a>(loc: &[u8], file: &'a [u8]) -> Result<(u64, &'a [u8])> {
    ensure!(loc.len() >= 8 && file.len() >= 16, "short ZDD header");
    let (v, data) = read_loose(file)?;
    ensure!(v >= 32 && v < data.len() as u64 && file[4] == 0xb1, "invalid ZDD split");
    ensure!(loose_header(&file[8..]) == file[..16] && loose_header(loc)[4] == file[4],
            "ZDD type or flags changed");
    ensure!((rd32(loc,0) ^ rd32(file,8)) & 0x80000000 == 0, "ZDD layout flag changed");
    Ok((v,data))
}

fn rez_unpack(loc: &mut [u8], bytes: &mut Vec<u8>, expected: Option<u64>) -> Result<()> {
    let (v, _) = rez_zdd(loc, bytes)?;
    ensure!(expected == Some(v), "ZDD virtual length changed");
    loc[..8].copy_from_slice(&bytes[8..16]);
    bytes.drain(..16);
    Ok(())
}

#[test]
fn rez85_split_roundtrip() {
    let mut loc = vec![0x2b,0,0,0,0x21,0,0,0,77];
    let mut file = loose_header(&[0x4b,0,0,0,0x31,0,0,0]).to_vec();
    file.extend(0..112u8);
    let original = file.clone();
    assert!(rez_zdd(&loc, &file[..127]).is_err());
    assert!(rez_unpack(&mut loc, &mut file, Some(32)).is_err());
    assert_eq!(file,original);
    rez_unpack(&mut loc,&mut file,Some(64)).unwrap();
    assert_eq!(file,original[16..]);
    assert_eq!(loc[8],77);
    assert_eq!(resource_words(&mut loc,file.len() as u64,Some(64)).unwrap(),64);
    assert_eq!(loose_resource(&loc,&file,Some(64)).unwrap(),original);
    let mut bad=original.clone(); bad[4]=0x62;
    assert!(rez_zdd(&loc,&bad).is_err());
}
"""
p.write_text(s)
