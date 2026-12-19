The broader reference search found two useful sources. Neither establishes
that REZ can load the finished suit yet.

OpenSix is MIT licensed. The inspected revision is
[`0c3b4f98fc17961788db65dfef9d789b400e7bf9`](https://github.com/mybugga/OpenSix/tree/0c3b4f98fc17961788db65dfef9d789b400e7bf9).
Its `Gta6GeometryWriter.cs` and `Gta6PedPartConverter.cs` describe and write
decoded native geometry. The reference license is retained beside this file.

| Structure | Field confirmed by the writer |
| --- | --- |
| Vertex declaration | 0x13C bytes; final u32 at +0x138 stores vertex count above ten flag bits |
| Vertex input header | Nonzero words before +0x5C link to declaration offsets in two-byte units |
| Geometry | Bone count at +0x2C; a matching inline vertex header at +0x50 must follow buffer changes |
| Meshlet wrapper | Meshlet and triangle u16 counts at +8/+0xA; references in bits 8–30 at +0xC |
| Model in palette mode | Bone count at +0x14 and low nine flag bits at +0x30 agree |
| Meshlet sphere | Centre coordinates use a 1/16 metre grid; binary16 radius rounds upward |

Both private decoded body references confirm the declaration count, wrapper
counts and inline header. Their normal top bits are zero, so the body encoder
keeps them zero even though OpenSix's normal writer chooses a different value.
Direct-mode flag meanings are not inferred from palette-mode conventions.
Both original meshlet spheres enclose all 25 referenced vertices. New packed
output checks sphere containment against the actual decoded positions, includes
quantization margin, and retains the suit's own palette.

The OpenSix converter still requires a native `.zdd` or `.zdr` template and
limits its system section to 64 KiB. It is not evidence that our larger `.zft`
fragment, its pages, or its shader configuration work in-game. Cone behavior,
resource pages, shader compatibility and registration remain outstanding.

The second source is the public
[Captain America OpenSix pack](https://gta6modsource.com/mods/captain-america-the-avengers),
credited to fakeplastic and uploaded by Kitten1337. The downloaded ZIP has
SHA-256 `396c3eba52dd0384c1d063954da9ba40e3fd608627e5345e3e2e8211d9e84fb7`.
Its nested `.o6ped` ZIP contains a manifest, 22 decoded character parts, and
texture sidecars. It was inspected as data; no installer or loader was run.

The main torso is resource kind 4 with a 4,816-byte system section and a
6,619,136-byte graphics section. Its 26 stored bone identifiers all resolve
against the existing 560-bone male reference. Only 16 overlap the Mark 85's
52 weighted bones: its bone table must not replace the suit's own palette.
Its palette-mode flags are `0x41A`, consistent with 26 entries.

The torso has an embedded 2048-square BC3 sRGB texture with ten mip levels;
5,595,136 bytes of tiled pixels are present. A valid `DiffuseTex` reference
points to that embedded texture. Bump/specular references are also present;
some refer to external textures. This supplies a real material-layout reference
that the earlier untextured body placeholder lacked. It does not yet establish
metallic/roughness channel mapping, emissive behavior, sidecar independence,
or runtime compatibility with REZ.

No public-pack assets are committed or included in REZ downloads. Redistribution
permission for that model is unverified; it is used as a private format reference.
The Iron Man asset remains the user's separately supplied, attributed Mark 85.
