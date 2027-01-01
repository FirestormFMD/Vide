#version 450

layout(set = 0, binding = 0) uniform sampler2D source;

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

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec2 v_pos;
layout(location = 0) out vec4 out_color;

float pick_radius(vec2 p, vec4 radii) {
    if (p.x < 0.0) {
        return p.y < 0.0 ? radii.x : radii.w;
    }
    return p.y < 0.0 ? radii.y : radii.z;
}

float rounded_rect(vec2 p, vec4 rect, vec4 radii) {
    vec2 half_size = rect.zw * 0.5;
    vec2 q = p - (rect.xy + half_size);
    float r = pick_radius(q, radii);
    vec2 d = abs(q) - half_size + r;
    return min(max(d.x, d.y), 0.0) + length(max(d, 0.0)) - r;
}

vec3 srgb_to_linear(vec3 c) {
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}

void main() {
    vec4 color = textureLod(source, v_uv, 0.0) * push.opacity;
    if (push.radii.x + push.radii.y + push.radii.z + push.radii.w > 0.0) {
        float cover = clamp(0.5 - rounded_rect(v_pos, push.rect, push.radii), 0.0, 1.0);
        color *= cover;
    }
    for (uint i = 0u; i < push.clip_count && i < 4u; i++) {
        color *= clamp(0.5 - rounded_rect(v_pos, push.clip_rect[i], push.clip_radii[i]), 0.0, 1.0);
    }
    if (push.srgb_target != 0u) {
        color.rgb = srgb_to_linear(color.rgb);
    }
    out_color = color;
}
