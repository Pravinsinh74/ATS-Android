// Screen-space ambient occlusion (ground-truth AO with bent normals), behaviour spec effects/ssao.md.
// One descriptor set for every pass (src/ssao.rs); each pass reads the bindings it names.
const float PI = 3.14159265;
const float SKY = 50000.0; // depths at or above this are "no geometry" (the sky is stored as 60000)

layout(set = 0, binding = 0, std140) uniform Params {
    vec4 cam_right;  // the camera's axes in world axes
    vec4 cam_up;
    vec4 cam_fwd;
    vec4 tan_size;   // x, y: tangent of the half field of view; z, w: full-resolution size in pixels
    vec4 cfg0;       // x slice angle offset, y noise offset add, z samples per side (max), w radius (m)
    vec4 cfg1;       // x thin-occluder blend, y max range (screen fraction), z mip scale, w 1 = use the history
    vec4 sharp;      // x depth, y normal sharpness of the blurs
    vec4 ao_apply;   // power, direction strength, reflection strength, floor
    vec4 prev0;      // view-space position in the previous frame's view space: rows of M, translation in w
    vec4 prev1;
    vec4 prev2;
} P;
layout(set = 0, binding = 1) uniform sampler2D gbuf;   // world normal xyz, view distance along the axis w (0 = nothing drawn)
layout(set = 0, binding = 2) uniform sampler2D zc;     // distance chain, mip 0 = full resolution
layout(set = 0, binding = 3) uniform sampler2D aosrc;  // the pass's input
layout(set = 0, binding = 4) uniform sampler2D aohist; // last frame's result
layout(set = 0, binding = 5) uniform sampler2D zhist;  // last frame's distance
layout(set = 0, binding = 6, r16f) uniform writeonly image2D zdst0;   // the chain's levels
layout(set = 0, binding = 7, r16f) uniform writeonly image2D zdst1;
layout(set = 0, binding = 8, r16f) uniform writeonly image2D zdst2;
layout(set = 0, binding = 9, r16f) uniform writeonly image2D zdst3;
layout(set = 0, binding = 10, r16f) uniform writeonly image2D zhist_next;  // this frame's distance, for the next frame
layout(set = 0, binding = 11, rgba8) uniform image2D aodst;
layout(set = 0, binding = 12, rgba8) uniform writeonly image2D aohist_next; // this frame's result, for the next frame

// The view-space position (right-handed, looking down -z) of texture coordinate uv at distance z along the axis.
vec3 view_pos(vec2 uv, float z) {
    return vec3((2.0 * uv.x - 1.0) * P.tan_size.x * z, (1.0 - 2.0 * uv.y) * P.tan_size.y * z, -z);
}

vec3 to_view(vec3 w) { return vec3(dot(w, P.cam_right.xyz), dot(w, P.cam_up.xyz), -dot(w, P.cam_fwd.xyz)); }

// The packing of the bent normal in two 8-bit channels: an equal-area hemisphere map.
vec2 pack_bent(vec3 b) { return b.xy / sqrt(8.0 * clamp(b.z, 0.0, 1.0) + 8.0) + 0.5; }
vec3 unpack_bent(vec2 rg) {
    vec2 f = 4.0 * rg - 2.0;
    float d = dot(f, f);
    return vec3(f * sqrt(max(1.0 - 0.25 * d, 0.0)), 1.0 - 0.5 * d);
}

// The stock shaders' arccosine: sqrt(1 - |x|) (pi/2 - 0.156583 |x|), mirrored for negative x.
float fast_acos(float x) {
    float a = abs(x);
    float r = sqrt(max(1.0 - a, 0.0)) * (1.57079637 - 0.156583 * a);
    return x >= 0.0 ? r : PI - r;
}
