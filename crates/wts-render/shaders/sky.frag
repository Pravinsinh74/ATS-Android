#version 460
// Sky: drawn after the opaque passes at the far plane, so it shades only the
// pixels nothing covered. Fog colour, sun disc and glow, and one cloud layer
// from value noise on a flat sheet (`sky_radiance` in common.glsl, which
// reflections share).
#include "common.glsl"
layout(location = 0) in vec2 i_ndc;
layout(location = 0) out vec4 o_color;

void main() {
    // Reverse-Z: depth 1 is the near plane, so this point lies on the view ray.
    // A mirror view has its own eye (common.glsl, view_eye).
    bool mirror = pc.bucket >= MIRROR_BUCKET;
    vec4 p = (is_cube_view() ? F.cube_inv_vp[cube_face_of(pc.bucket)] : mirror ? F.mirror_inv_vp[mirror_of(pc.bucket)] : F.inv_view_proj) * vec4(i_ndc, 1.0, 1.0);
    vec3 dir = normalize(p.xyz / p.w - view_eye());
    o_color = vec4(tonemap(sky_radiance(dir, 1.0)), 1.0);
    // The ID view (draw.frag, view 17): the sky is material 65535, kind 255.
    if (F.flags.y == 17u) o_color = vec4(1.0);
}
