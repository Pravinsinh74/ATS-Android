// Glass family of draw.frag (docs/materials.md section 4.18, from SCS Blender Tools (GPL-2.0-or-later)
// eut2/glass/__init__.py). Included by draw.frag only.

// Glass has no base colour: diffuse times tint (docs/materials.md section 4.18).
vec3 glass_base(Material M) {
    return M.tint.rgb * unpackUnorm4x8(M.k.w).rgb;
}

// Glass keeps every pixel: its base alpha is a specular map, not coverage.
// Vehicle glass is one-sided (SCS Blender Tools eut2/glass/__init__.py turns back-face culling
// on): a pane has an outer and an inner sheet, and each is seen from its own side only.
void glass_one_sided(Material M) {
#ifdef WTS_OLD
    if (M.k.x == FX_GLASS && (M.k.y & ENV_VEHICLE) != 0u && dot(i_nrm, i_rel) > 0.0) discard;
#else
    // Glass is never in the opaque pass (its class is blended, or cut-out), and night-light quads
    // are always blended (scene.rs), so the opaque variant holds no discard and keeps early depth.
    if (PASS != 0u && M.k.x == FX_GLASS && (M.k.y & ENV_VEHICLE) != 0u && dot(i_nrm, i_rel) > 0.0) discard;
#endif
}

// Glass (docs/materials.md section 4.18, from SCS Blender Tools eut2/glass/__init__.py):
// it is as opaque as its reflection is bright, or as its tint is dark, coloured or
// marked opaque. BT works in display range; here both parts are tone-mapped first and
// laid over the picture behind (premultiplied, then divided for the blend).
// `col` and `alpha` come in as the lit surface and leave as the pane.
void glass_blend(Material M, bool extras, vec3 vc2, vec3 body, vec3 shine, inout vec3 col, inout float alpha) {
    vec4 tint = unpackUnorm4x8(M.k.w);
    float hi = max(tint.r, max(tint.g, tint.b)), lo = min(tint.r, min(tint.g, tint.b));
    float va2 = extras ? 2.0 * i_col.a : 1.0;
    float tint_a = clamp(max(max(1.0 - hi, hi > 0.0 ? (hi - lo) / hi : 0.0), tint.a * va2), 0.0, 1.0);
    vec3 refl = tonemap(shine);
    float own = tint_a;
    {
        // Vehicle and world glass alike: the tint multiplies what is behind the pane (a grey tint of 0.6 lets
        // 60% through and adds nothing of its own); `tint_opacity` is how much of the pane is
        // the lit tint colour instead. BT's preview rule above paints the pane with its lit
        // tint, which turned pale-tinted windshields white. The game's own blend is not
        // public; this one is ours.
        own = clamp(tint.a * va2, 0.0, 1.0);
        // The pane's vertex colour darkens it as the tint does (BT: Cd = diffuse * tint * vc2).
        // Eight stock cab and chase pairs on the Barstow job routes (docs/parity-set.md, "Cab view")
        // put the windshield at about 0.75 of the road's light; the file values give 0.7 to 0.93.
        // Stock (specs/effects/cab-glass.md 1): what is behind is multiplied by (1 - opacity) x (tint x 2 x vertex colour)^2,
        // about 0.32 to 0.37 for the cab glass; this is its luminance (the sheet behind is already tone-mapped, so a scalar).
        vec3 gt = tint.rgb * vc2;
        tint_a = clamp(1.0 - dot((1.0 - own) * gt * gt, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    }
    alpha = max(clamp(max(refl.r, max(refl.g, refl.b)), 0.0, 1.0), tint_a);
    col = min((refl + own * tonemap(body)) / max(alpha, 0.001), vec3(1.0));
}
