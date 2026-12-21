//! Compare trusted, already decoded, single-drawable experimental fragments.
use anyhow::{ensure, Context, Result};
use serde_json::json;
use std::fs::File;
use std::io::{self, Read, Write};

#[allow(dead_code, unused_imports)]
#[path = "target/model_read_only.rs"]
mod model;

fn main() -> Result<()> {
    let mut summary = false;
    let mut input = None;
    for arg in std::env::args_os().skip(1) {
        if arg == "--summary" {
            summary = true;
        } else {
            ensure!(input.is_none(), "expected just one decoded input");
            input = Some(arg);
        }
    }
    let mut file = File::open(input.context("usage: rez-upstream-reader FILE [--summary]")?)?;
    let mut header = [0u8; 16];
    file.read_exact(&mut header)?;
    ensure!(&header[..4] == b"RSC8" && header[4] == 0x62, "expected decoded RSC8 0x62");
    let virt = (u32::from_le_bytes(header[8..12].try_into()?) & 0x7fff_fff0) as usize;
    let phys = (u32::from_le_bytes(header[12..].try_into()?) & 0xffff_fff0) as usize;
    ensure!((32..=32 * 1024 * 1024).contains(&virt) && (16..=256 * 1024 * 1024).contains(&phys),
            "invalid arena sizes");
    ensure!(file.metadata()?.len() == (16 + virt + phys) as u64, "resource length mismatch");
    let mut data = vec![0; virt + phys];
    file.read_exact(&mut data)?;
    let root = u64::from_le_bytes(data[24..32].try_into()?)
        .checked_sub(0x5000_0000).context("invalid fragment pointer")?;
    ensure!(root < virt as u64 && root % 16 == 0, "drawable outside virtual arena");
    let locations = model::locate(&data, virt)?;
    ensure!(locations.len() == 1 && locations[0].0 == root as usize,
            "missing, unreachable or ambiguous drawable");
    let mut drawables = model::drawables(&data, virt)?;
    ensure!(drawables.len() == 1, "ambiguous upstream parse");
    let d = drawables.remove(0);
    ensure!(!d.bones.is_empty() && d.geometries.len() == locations[0].1.len(),
            "missing fragment skeleton or geometry mismatch");
    let mut geometries = Vec::new();
    let mut vertex_count = 0;
    let mut triangle_count = 0;
    for g in &d.geometries {
        let n = g.positions.len();
        ensure!(n > 0 && !g.indices.is_empty() && g.indices.len() % 3 == 0, "empty or incomplete mesh");
        ensure!(g.positions.iter().flatten().chain(g.normals.iter().flatten())
            .chain(g.uvs.iter().flatten().flatten()).all(|x| x.is_finite()), "nonfinite vertex data");
        vertex_count += n;
        triangle_count += g.indices.len() / 3;
        let mut geo = json!({
            "vertex_count": n, "triangle_count": g.indices.len()/3, "shader": g.shader,
            "normal_count": g.normals.len(), "skin_count": g.weights.len(),
            "uv_count": g.uvs.as_ref().map_or(0, Vec::len)
        });
        if !summary {
            geo["positions"] = json!(g.positions);
            geo["normals"] = json!(g.normals);
            geo["uvs"] = json!(g.uvs);
            geo["joints"] = json!(g.joints);
            geo["weights"] = json!(g.weights);
            geo["indices"] = json!(g.indices);
        }
        geometries.push(geo);
    }
    let mut result = json!({
        "drawable": root, "game_ready": false,
        "bone_count": d.bones.len(),
        "bone_names": d.bones.iter().map(|b| &b.name).collect::<Vec<_>>(),
        "geometry_count": geometries.len(),
        "vertex_count": vertex_count, "triangle_count": triangle_count
    });
    result["geometries"] = serde_json::Value::Array(geometries);
    let mut output = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut output, &result)?;
    writeln!(output)?;
    output.flush()?;
    Ok(())
}
