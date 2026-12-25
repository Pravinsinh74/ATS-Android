#version 460
// 2D overlay (src/overlay.rs): positions in pixels of the target, y down.

layout(push_constant) uniform Push {
    vec2 scale; // 2 / target size, in overlay pixels
} pc;

layout(location = 0) in vec2 in_pos;
layout(location = 1) in vec2 in_uv;
layout(location = 2) in vec4 in_color; // sRGB-encoded, straight alpha

layout(location = 0) out vec2 out_uv;
layout(location = 1) out vec4 out_color;

void main() {
    out_uv = in_uv;
    // The targets are sRGB formats: blend in linear light.
    vec3 c = in_color.rgb;
    vec3 lin = mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
    out_color = vec4(lin, in_color.a);
    gl_Position = vec4(in_pos * pc.scale - 1.0, 0.0, 1.0);
}
