// Mult family of draw.frag: effects that multiply the base by a second texture (`mult`, `mult.iamod`,
// `oclu`). Formulas: docs/materials.md section 4, from SCS Blender Tools (GPL-2.0-or-later)
// eut2/dif_spec_mult_dif_spec/__init__.py, eut2/dif_spec_mult_dif_spec_iamod_dif_spec/__init__.py and
// eut2/dif_spec_oclu/__init__.py. Each returns the factor for the base. Included by draw.frag only.

vec4 mult_layer(Material M) {
    return tex(M.m.z, i_uv12.xy);
}

vec4 mult_iamod_layer(Material M, float va) {
    return tex(M.m.z, i_uv12.xy) * mix(tex_or_white(M.m.w, i_uv12.zw), vec4(1.0), clamp(2.0 * va, 0.0, 1.0));
}

// The occlusion also scales the reflection (docs/materials.md section 4.17).
float oclu_layer(Material M) {
    return tex(M.m.z, i_uv12.xy).r;
}
