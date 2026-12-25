#version 460
// Lamp flares: the flare texture times its opacity times the flare's colour, added to the
// picture (docs/day-night.md). The colour already holds the exposure; no fog, no tone curve.
#include "common.glsl"
layout(location = 0) in vec2 i_uv;
layout(location = 1) flat in vec4 i_col;
layout(location = 0) out vec4 o_color;

void main() {
    vec4 t = texture(sampler2D(textures[nonuniformEXT(uint(i_col.a))], samp), i_uv);
    o_color = vec4(t.rgb * t.a * i_col.rgb, 1.0);
}
