#ifndef REZ_RT_GEOMETRY_INCLUDED
#define REZ_RT_GEOMETRY_INCLUDED

// Match rez-shader/src/emit/rayquery.rs. rez-gpu/src/rt.rs builds triangle
// BLASes only. Preserve the original static flags by default for A/B captures.
#ifndef REZ_RT_TRIANGLE_ONLY
#define REZ_RT_TRIANGLE_ONLY 0
#endif
#if REZ_RT_TRIANGLE_ONLY
#define REZ_RT_FLAGS(flags) ((flags) | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES)
#else
#define REZ_RT_FLAGS(flags) flags
#endif

#endif
