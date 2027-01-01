#version 450

layout(push_constant) uniform Push {
    vec4 rect;
    vec4 radii;
    vec2 viewport;
    float opacity;
    uint srgb_target;
    uint clip_count;
    vec4 clip_rect[4];
    vec4 clip_radii[4];
} push;

layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec2 v_pos;

void main() {
    vec2 corner = vec2(gl_VertexIndex & 1, (gl_VertexIndex >> 1) & 1);
    vec2 pos = push.rect.xy + corner * push.rect.zw;
    v_pos = pos;
    v_uv = pos / push.viewport;
    gl_Position = vec4(pos / push.viewport * 2.0 - 1.0, 0.0, 1.0);
}
