#version 460
// Lamp flares (docs/day-night.md): one camera-facing quad per entry of the frame's flare
// list, six vertices each, no vertex buffer. The quad's size, its place on the flare's
// plane and its texture rectangle are those of the game's own flare model.
#include "common.glsl"
layout(location = 0) out vec2 o_uv;
layout(location = 1) flat out vec4 o_col;

void main() {
    uint i = uint(gl_InstanceIndex);
    int k = int[6](0, 1, 2, 2, 1, 3)[gl_VertexIndex];
    vec2 c = vec2(float(k & 1), float(k >> 1));
    vec3 p = F.flare_pos[i].xyz;
    float dist = max(length(p), 0.01);
    vec3 dir = p / dist;
    vec3 right = normalize(cross(dir, vec3(0.0, 1.0, 0.0)));
    vec3 up = cross(right, dir);
    vec4 r = F.flare_rect[i];
    vec2 q = r.xy + (c * 2.0 - 1.0) * r.zw;
    // Pulled towards the camera, so the lamp's own housing does not cut the quad in half.
    vec3 w = p + right * q.x + up * q.y - dir * min(F.flare_col[i].w, dist * 0.5);
    gl_Position = F.view_proj * vec4(w, 1.0);
    vec4 uv = F.flare_uv[i];
    o_uv = mix(uv.xy, uv.zw, c);
    o_col = vec4(F.flare_col[i].rgb, F.flare_pos[i].w);
}
