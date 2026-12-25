#version 460
// Sun-shadow pass: depth only. Cut-out materials test their alpha.
#include "common.glsl"
layout(location = 1) in vec3 i_nrm;
layout(location = 2) in vec2 i_uv;
layout(location = 3) flat in uint i_mat;
layout(location = 4) in vec4 i_col;

void main() {
    Material M = mats[i_mat & ~HAS_EXTRAS];
    // What is printed on a sign board lies a few millimetres over the panel and casts no shadow.
    if (M.k.x == FX_SIGN || M.k.x == FX_MSDF) discard;
    if ((M.m.y & MAT_CUTOUT) != 0u && M.m.x != 0xFFFFFFFFu) {
        if (M.k.x == FX_LEAVES && M.m.z != 0xFFFFFFFFu) {
            // effects/leaves.md 6: vertices with the packed-mode shadow_off flag or with fade_in set are dropped, and a pixel
            // casts only if mask.a >= sat((0.5 N.toSun + 0.5)^2 + 0.001); the base alpha and the vertex alpha are not read.
            // A detail tuft's vertex rgb is its palette tint, not the leaves flags: nothing to decode there.
            if ((i_mat & HAS_EXTRAS) != 0u && (M.m.y & MAT_DETAIL) == 0u) {
                vec3 b = floor(i_col.rgb * 255.0 + 0.5);
                bool fade_in, shadow_off = false;
                if (i_col.g >= 0.5 && i_col.b >= 0.5) {
                    fade_in = floor((b.g - 128.0) / 42.0) == 1.0;
                    shadow_off = b.b - 128.0 >= 64.0;
                } else {
                    fade_in = i_col.g >= 0.5;
                }
                if (fade_in || shadow_off) discard;
            }
            float w = 0.5 * dot(normalize(i_nrm), F.sun.xyz) + 0.5;
            if (texture(sampler2D(textures[nonuniformEXT(M.m.z)], samp), i_uv).a < clamp(w * w + 0.001, 0.0, 1.0)) discard;
        } else if (texture(sampler2D(textures[nonuniformEXT(M.m.x)], samp), i_uv).a < 0.05) {
            discard;
        }
    }
}
