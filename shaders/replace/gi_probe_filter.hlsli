// Shared by the opaque and translucent Final Gather replacements.

float3 normalize_or(float3 value, float3 fallback)
{
    float squared = dot(value, value);
    return squared > 0.0f && isfinite(squared) ? normalize(value) : fallback;
}

float3 bent_normal_tap(Texture2D<float4> tex, int2 pixel, int2 extent)
{
    // A cleared padding texel or an out-of-bounds load decodes to
    // (-1,-1,-1), which can look like valid occlusion on some surfaces.
    if (any(pixel < 0) || any(pixel >= extent))
        return 0.0f;
    return mad(tex.Load(int3(pixel, 0)).xyz, 2.0f, -1.0f);
}

float3 filter_bent_normal(Texture2D<float4> tex, int2 pixel, int2 render_extent, float3 normal)
{
    uint width, height;
    tex.GetDimensions(width, height);
    int2 extent = min(render_extent, int2(width, height));
    if (any(pixel < 0) || any(pixel >= extent))
        return normal;

    float3 right = bent_normal_tap(tex, pixel + int2(1, 0), extent);
    float3 left = bent_normal_tap(tex, pixel - int2(1, 0), extent);
    float3 down = bent_normal_tap(tex, pixel + int2(0, 1), extent);
    float3 up = bent_normal_tap(tex, pixel - int2(0, 1), extent);
    float3 center = bent_normal_tap(tex, pixel, extent);

    float wr = dot(right, normal) > 0.0f ? 0.8f : 0.0f;
    float wl = dot(left, normal) > 0.0f ? 0.8f : 0.0f;
    float wd = dot(down, normal) > 0.0f ? 0.8f : 0.0f;
    float wu = dot(up, normal) > 0.0f ? 0.8f : 0.0f;
    float inv_weight = 1.0f / (1.0f + wr + wl + wd + wu);
    float3 average = (center + wr * right + wl * left + wd * down + wu * up) * inv_weight;
    float length_average = (length(center) + wr * length(right) + wl * length(left)
                           + wd * length(down) + wu * length(up)) * inv_weight;
    return normalize_or(average, normal) * length_average;
}
