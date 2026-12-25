#version 460
// The overlay's line set: a solid colour with the edge smoothed over one pixel.
// `in_across.x` runs from -1 to 1 across the band; how fast it changes from one
// pixel to the next gives the band's width in pixels here, flat or tilted.

layout(location = 0) in vec4 in_color;
layout(location = 1) in vec2 in_across;

layout(location = 0) out vec4 out_color;

void main() {
    float cover = clamp((1.0 - abs(in_across.x)) / max(fwidth(in_across.x), 1e-6) + 0.5, 0.0, 1.0);
    out_color = vec4(in_color.rgb, in_color.a * cover);
}
