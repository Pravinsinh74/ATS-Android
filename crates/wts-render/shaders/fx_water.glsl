// Water family of draw.frag: the water surface and wet surfaces in rain. Included by draw.frag only.

// Water has no texture yet: one colour.
const vec4 WATER_COLOR = vec4(0.16, 0.24, 0.27, 1.0);

// Wet surfaces during rain: upward-facing roads/ground/vehicles darken and gain specular + Fresnel sheen.
void wet_surface(Material M, vec3 n, inout vec4 c, inout vec3 spec_c, inout float spec_exp, out float wet, out float wet_puddle) {
    wet = 0.0;
    wet_puddle = 0.0;
    if (F.weather.x > 0.001 && (M.m.y & (MAT_VEG | MAT_WATER | MAT_LIGHT | MAT_LAMP | MAT_MIRROR)) == 0u && M.k.x != FX_GLASS && M.k.x != FX_LEAVES && M.k.x != FX_GRASS) {
        float up = smoothstep(0.65, 0.94, n.y);
        vec2 wpos = i_cam.xz + F.cam_hi.xz + F.cam_lo.xz;
        wet_puddle = smoothstep(0.35, 0.75, sky_noise(wpos * 0.14));
        wet = F.weather.x * up;
        c.rgb *= mix(1.0, mix(0.76, 0.60, wet_puddle), wet);
        spec_c = mix(spec_c, max(spec_c, vec3(0.35 * F.weather.z)), wet * mix(0.6, 1.0, wet_puddle));
        spec_exp = mix(spec_exp, max(spec_exp, 52.0), wet);
    }
}

// What a wet surface reflects of the sky, added to the highlight.
vec3 wet_sheen(vec3 n, vec3 V, float wet, float wet_puddle) {
    float nv = clamp(dot(n, V), 0.0, 1.0);
    float fresnel = 0.04 + 0.96 * pow(1.0 - nv, 4.0);
    vec3 refl = env_radiance(reflect(-V, n));
    return refl * (F.weather.w * wet * mix(0.22, 0.55, wet_puddle) * fresnel);
}
