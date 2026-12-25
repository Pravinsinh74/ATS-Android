#version 460
// 2D overlay (src/overlay.rs): vertex colour times the atlas texel. The font
// atlas is one channel, viewed as (1, 1, 1, coverage). A signed distance
// field (the game's UI fonts and icons) is viewed with the field in alpha:
// its 0.5 contour is the edge, smoothed over about one pixel.

layout(set = 0, binding = 0) uniform sampler2D atlas;

layout(push_constant) uniform Push {
    vec2 scale;
    float sdf; // 1 for a signed distance field in alpha, 2 for a multi-channel one in rgb
    float pad;
} pc;

layout(location = 0) in vec2 in_uv;
layout(location = 1) in vec4 in_color;

layout(location = 0) out vec4 out_color;

void main() {
    vec4 t = texture(atlas, in_uv);
    if (pc.sdf > 0.5) {
        // The median of three channels keeps corners sharp (multi-channel field).
        float d = pc.sdf > 1.5 ? max(min(t.r, t.g), min(max(t.r, t.g), t.b)) : t.a;
        float w = max(fwidth(d) * 0.7, 1e-4);
        out_color = vec4(in_color.rgb, in_color.a * smoothstep(0.5 - w, 0.5 + w, d));
    } else {
        out_color = in_color * t;
    }
}
