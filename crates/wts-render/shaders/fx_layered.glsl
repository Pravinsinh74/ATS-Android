// Layered family of draw.frag: effects that lay a second texture over the base by a weight
// (`amod`, `dif.weight.dif`, `dif.spec.over.dif.opac`). Formulas: docs/materials.md section 4, from
// SCS Blender Tools (GPL-2.0-or-later) eut2/dif_weight_dif/__init__.py and
// eut2/dif_spec_over_dif_opac/__init__.py; `amod` has no public graph and follows our behaviour
// spec of the stock frame (layer by mask times vertex alpha). Included by draw.frag only.

// `c` is the tinted base, `va` the vertex alpha.
vec4 amod_layer(Material M, vec4 base, vec4 c, float va) {
    // Vertex alpha above 0.5 multiplies the over layer onto the base, below 0.5
    // replaces the base with it, exactly 0.5 shows the base alone.
    float s = 2.0 * va - 1.0;
    float w = tex_or_white(M.m.w, i_uv12.xy).r * abs(s);
    vec4 over = tex(M.m.z, i_uv12.xy);
    if (s > 0.0) over *= base;
    c = mix(c, over, w);
    return c;
}

// `va` is the vertex alpha itself, 1 for a mesh with no colour: c = mix(B1, B2, V.a) (specs/effects/weight.md 2; it was twice V.a).
vec3 weight_layer(Material M, vec4 base, float va) {
    return M.tint.rgb * mix(base.rgb, tex(M.m.z, i_uv12.xy).rgb, clamp(va, 0.0, 1.0));
}

vec3 over_opac_layer(Material M, vec4 base) {
    vec4 over = tex(M.m.z, i_uv12.xy);
    return M.tint.rgb * mix(base.rgb, over.rgb, over.a);
}

// `dif.spec.weight.weight.dif.spec.weight...tg0.tg1` (behaviour spec yard-rows-14-17.md 4.1): both layers
// tile from the world position, `texgen_0_gen` and `texgen_1_gen` metres per repeat (M.k.z, M.k.w as f32 bits);
// the vertex alpha is the weight itself, and a mesh with no vertex colour reads 1 (all second layer).
// The whole-tile part of the camera's position is folded in separately so a far-from-origin coordinate keeps its precision.
vec2 tg_uv(float tile) {
    vec2 hi = F.cam_hi.xz / tile;
    return fract(hi) + (i_cam.xz + F.cam_lo.xz) / tile;
}

vec4 weight_tg_layer(Material M, bool extras, out float spec_a) {
    float m = extras ? i_col.a : 1.0;
    vec4 b1 = tex_or_white(M.m.x, tg_uv(uintBitsToFloat(M.k.z)));
    vec4 b2 = tex_or_white(M.m.z, tg_uv(uintBitsToFloat(M.k.w)));
    spec_a = mix(b1.a, b2.a, m);
    return vec4(M.tint.rgb * mix(b1.rgb, b2.rgb, m), 1.0);
}
