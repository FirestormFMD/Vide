#version 450

layout(set = 0, binding = 0) uniform sampler2D source;

layout(push_constant) uniform Push {
    uint srgb_target;
} push;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

vec3 srgb_to_linear(vec3 c) {
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}

void main() {
    vec4 color = textureLod(source, v_uv, 0.0);
    if (push.srgb_target != 0u) {
        color.rgb = srgb_to_linear(color.rgb);
    }
    out_color = color;
}
