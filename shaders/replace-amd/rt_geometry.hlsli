#ifndef REZ_RT_GEOMETRY_INCLUDED
#define REZ_RT_GEOMETRY_INCLUDED

// Match the translated ray queries. The host rejects procedural geometry
// when building its BLASes. Define REZ_RT_TRIANGLE_ONLY=0 for comparison.
#ifndef REZ_RT_TRIANGLE_ONLY
#define REZ_RT_TRIANGLE_ONLY 1
#endif
#if REZ_RT_TRIANGLE_ONLY
#define REZ_RT_FLAGS(flags) ((flags) | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES)
#else
#define REZ_RT_FLAGS(flags) flags
#endif

#endif
