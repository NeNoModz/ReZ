# Decoded fragment cross-check

Build with Python 3 and stable Rust from this directory.

```sh
python3 prepare_source.py
cargo build --release
target/release/rez-upstream-reader path/to/decoded.zft --summary
target/release/rez-upstream-reader path/to/decoded.zft > readback.json
```

The preparation step downloads only [src/model.rs](https://github.com/0x000NULL/vicerpf/blob/8577dd196c24e49135ab8790611a69ed57ecb6da/src/model.rs).
For local preparation pass the original file path to the Python command.
It checks the full source SHA-256, then stages the unmodified prefix through
`positions` with an attribution comment in `target/model_read_only.rs`.
Rerun preparation after cleaning the build directory. Distribute
`UPSTREAM_LICENSE.txt` with the helper.

Use only trusted, locally validated decoded RSC8 0x62 single-drawable fragments.
The harness requires a unique upstream `locate` result matching the fragment
root pointer and invokes upstream `drawables`. An upstream warning can mean
missing normals or skin data. Check the corresponding counts before comparing.
Full JSON contains flat triangle indices, native-space positions, normalized
normals, optional UVs, and eight joint and byte-weight lanes per skinned vertex.
Upstream returns joint zero for zero-weight lanes. Summary mode retains names
and counts and omits mesh arrays.

This is an offline geometry comparison. It does not validate runtime resource
pages, material binding, culling, registration or in-game behavior. Keep inputs
and JSON output private and outside version control.
