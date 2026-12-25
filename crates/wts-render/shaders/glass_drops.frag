#version 460
// Windshield raindrop shading from material/environment/blobs_rain.tobj (4x4 RG normal + alpha mask).
#include "common.glsl"

layout(location = 0) in vec2 i_uv;
layout(location = 1) in vec3 i_pos;
layout(location = 2) flat in vec3 i_right;
layout(location = 3) flat in vec3 i_up;
layout(location = 4) flat in float i_alpha;
layout(location = 5) flat in uint i_slot;
layout(location = 6) flat in float i_dist;
layout(location = 0) out vec4 o_color;

void main() {
    if (i_slot == 0xFFFFFFFFu) discard;
    vec4 t = texture(sampler2D(textures[nonuniformEXT(i_slot)], samp), i_uv);
    // `blobs_rain.tobj` alpha peaks near 164/255 (~0.64); normalize smoothly to full mask coverage.
    float mask = smoothstep(0.04, 0.56, t.a);
    if (mask * i_alpha < 0.008) discard;

    vec3 V = normalize(-i_pos);
    vec3 plane_n = normalize(cross(i_right, i_up));
    if (dot(plane_n, V) < 0.0) plane_n = -plane_n;

    // `blobs_rain.tobj` encodes tangent perturbation in RG around ~0.39 inside each blob.
    vec2 dn = (t.rg - vec2(0.39, 0.39)) * 2.6 * (0.5 + 0.5 * clamp(i_dist, 0.0, 4.0) * 0.25);
    vec3 N = normalize(plane_n + i_right * (dn.x * 0.65) - i_up * (dn.y * 0.65));

    float nv = clamp(dot(N, V), 0.0, 1.0);
    float fresnel = 0.04 + 0.96 * pow(1.0 - nv, 4.0);
    vec3 R_dir = normalize(reflect(-V, N));
    vec3 T_dir = normalize(refract(-V, N, 1.0 / 1.333));

    vec3 refr = sky_radiance(T_dir, 0.0);
    vec3 refl = env_radiance(R_dir);
    vec3 bead = mix(refr * 0.85, refl * 1.15, clamp(fresnel * 1.5, 0.0, 1.0));

    vec3 H_sky = normalize(normalize(vec3(0.0, 0.85, -0.35)) + V);
    float spec = pow(clamp(dot(N, H_sky), 0.0, 1.0), 48.0);
    bead += (F.sky_amb.rgb * 0.70 + F.sun_spec.rgb * 0.30) * spec;

    // Thin dark meniscus rim helps droplets read cleanly against both bright sky and dark dash.
    float rim = smoothstep(0.04, 0.22, t.a) * (1.0 - smoothstep(0.24, 0.52, t.a));
    bead *= mix(1.0, 0.35, rim);

    vec3 col = tonemap(bead);
    float alpha = clamp(mask * i_alpha * mix(0.38, 0.90, max(fresnel, rim)), 0.0, 0.92);
    o_color = vec4(col, alpha);
}
