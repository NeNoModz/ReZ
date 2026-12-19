"""Compare pinned upstream-reader output with the source suit, offline only."""
import argparse
import hashlib
import json
from pathlib import Path

from game_rig import load_rig
from native_import import compare_readback, load_parts, require


def verify(glb, template, reader_json, vertex_layout="float"):
    rig = load_rig(template)
    parts, _, digest = load_parts(glb, rig)
    require(reader_json.stat().st_size <= 256 << 20, "Upstream JSON exceeds the study limit")
    data = json.loads(reader_json.read_text(encoding="utf-8"))
    require(data["bone_count"] == rig["bone_count"] and
            data["bone_names"] == [b["name"] for b in rig["bones"]], "Upstream skeleton differs")
    require(data["geometry_count"] == len(parts) == len(data["geometries"]), "Upstream geometry count differs")
    rows = []
    for geo in data["geometries"]:
        count = geo["vertex_count"]
        require(geo["normal_count"] == geo["uv_count"] == geo["skin_count"] == count,
                "Upstream dropped a vertex stream")
        require(len(geo["indices"]) == geo["triangle_count"] * 3, "Incomplete upstream triangles")
        for joints, weights in zip(geo["joints"], geo["weights"]):
            require(len(joints) == len(weights) == 8 and not any(weights[4:]),
                    "Unexpected extra influence set")
        rows.append({"positions": geo["positions"], "normals": geo["normals"], "uvs": geo["uvs"],
                     "joints": [r[:4] for r in geo["joints"]], "weights": [r[:4] for r in geo["weights"]],
                     "triangles": list(zip(geo["indices"][::3], geo["indices"][1::3], geo["indices"][2::3]))})
    errors = compare_readback(parts, {"geometries": rows},vertex_layout)
    return {"game_ready": False, "upstream_parser_checked": True,
            "upstream_commit": "8577dd196c24e49135ab8790611a69ed57ecb6da",
            "vertex_layout": vertex_layout,
            "source_glb_sha256": digest,
            "reader_json_sha256": hashlib.sha256(reader_json.read_bytes()).hexdigest(),
            "bone_count": data["bone_count"], "geometry_count": len(rows),
            "vertex_count": sum(len(r["positions"]) for r in rows),
            "triangle_count": sum(len(r["triangles"]) for r in rows), "roundtrip": errors}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--glb", type=Path, required=True)
    parser.add_argument("--decoded-template", type=Path, required=True)
    parser.add_argument("--reader-json", type=Path, required=True)
    parser.add_argument("--vertex-layout",choices=("float","donor-packed"),default="donor-packed")
    args = parser.parse_args()
    print(json.dumps(verify(args.glb, args.decoded_template, args.reader_json,args.vertex_layout), indent=2))
