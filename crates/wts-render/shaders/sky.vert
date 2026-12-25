#version 460
layout(location = 0) out vec2 o_ndc;
void main() {
    vec2 p = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    o_ndc = p * 2.0 - 1.0;
    gl_Position = vec4(o_ndc, 0.0, 1.0);
}
