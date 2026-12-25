#version 460
// Windshield raindrop quad on the cab glass plane (`glass_drops.rs`).
#include "common.glsl"

layout(location = 0) out vec2 o_uv;
layout(location = 1) out vec3 o_pos;
layout(location = 2) flat out vec3 o_right;
layout(location = 3) flat out vec3 o_up;
layout(location = 4) flat out float o_alpha;
layout(location = 5) flat out uint o_slot;
layout(location = 6) flat out float o_dist;

void main() {
    GlassDrop d = glass_drops[uint(gl_InstanceIndex)];
    int k = int[6](0, 1, 2, 2, 1, 3)[gl_VertexIndex];
    vec2 c = vec2(float(k & 1), float(k >> 1));
    vec2 q = c * 2.0 - 1.0;

    float r = d.pos_radius.w;
    float stretch = max(d.right_stretch.w, 1.0);
    vec3 right = d.right_stretch.xyz;
    vec3 up = d.up_alpha.xyz;
    vec3 pos = d.pos_radius.xyz + right * (q.x * r) + up * (q.y * r * stretch);

    gl_Position = F.view_proj * vec4(pos, 1.0);
    uint tile = d.meta.x & 15u;
    vec2 cell = vec2(float(tile & 3u), float(tile >> 2u)) * 0.25;
    // Inset slightly inside each 4x4 cell so bilinear filtering never bleeds neighbors.
    o_uv = cell + mix(vec2(0.03), vec2(0.97), vec2(c.x, 1.0 - c.y)) * 0.25;
    o_pos = pos;
    o_right = right;
    o_up = up;
    o_alpha = d.up_alpha.w;
    o_slot = d.meta.y;
    o_dist = uintBitsToFloat(d.meta.z);
}
