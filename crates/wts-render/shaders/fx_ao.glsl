// Screen-space occlusion in draw.frag (behaviour spec effects/ssao.md 2): the result of src/ssao.rs read at the
// fragment's pixel. Camera passes of opaque and cut-out draws only; mirrors, the vehicle cube and blended draws have none.
bool g_ao_on = false;
float g_ao = 1.0;      // AO, 1 open
float g_ro = 1.0;      // reflection occlusion
vec3 g_bent = vec3(0.0, 1.0, 0.0); // bent normal, world axes

void ao_read() {
    vec4 s = texelFetch(sampler2D(ssao_tex, samp), ivec2(gl_FragCoord.xy), 0);
    vec2 f = 4.0 * s.rg - 2.0;
    float dd = dot(f, f);
    vec3 b = vec3(f * sqrt(max(1.0 - 0.25 * dd, 0.0)), 1.0 - 0.5 * dd);
    g_bent = normalize(F.ao_cam[0].xyz * b.x + F.ao_cam[1].xyz * b.y - F.ao_cam[2].xyz * b.z);
    g_ao = s.a;
    g_ro = s.b;
    g_ao_on = true;
}

// The occlusion of the direct light from unit direction L (toward the light): a cone around the bent normal
// of half angle acos(sqrt(1 - AO)); applies to the sun's visibility and to each local light.
float ao_light(vec3 L) {
    if (!g_ao_on) return 1.0;
    float st = F.ao_apply.y;
    float v;
    if (st < 0.0) {
        v = 1.0 - clamp(abs(st) * (1.0 - g_ao), 0.0, 1.0);
    } else {
        float cone = sqrt(max(1.0 - g_ao, 0.0));
        v = 1.0 - clamp(clamp((cone - dot(g_bent, L)) * 0.5, 0.0, 1.0) * st, 0.0, 1.0);
    }
    return clamp(F.ao_apply.w + (1.0 - F.ao_apply.w) * pow(v, F.ao_apply.x), 0.0, 1.0);
}
