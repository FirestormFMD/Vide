#version 450

layout(set = 0, binding = 0) uniform sampler2D source;

layout(push_constant) uniform Push {
    vec2 texel;
    vec2 direction;
    float sigma;
} push;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

void main() {
    float sigma = max(push.sigma, 0.001);
    vec4 color = textureLod(source, v_uv, 0.0) * 0.2270270270;
    float w1 = 0.1945945946;
    float w2 = 0.1216216216;
    float w3 = 0.0540540541;
    float w4 = 0.0162162162;
    vec2 stepv = push.direction * push.texel * max(sigma * 0.75, 1.0);
    color += textureLod(source, v_uv + stepv * 1.0, 0.0) * w1;
    color += textureLod(source, v_uv - stepv * 1.0, 0.0) * w1;
    color += textureLod(source, v_uv + stepv * 2.0, 0.0) * w2;
    color += textureLod(source, v_uv - stepv * 2.0, 0.0) * w2;
    color += textureLod(source, v_uv + stepv * 3.0, 0.0) * w3;
    color += textureLod(source, v_uv - stepv * 3.0, 0.0) * w3;
    color += textureLod(source, v_uv + stepv * 4.0, 0.0) * w4;
    color += textureLod(source, v_uv - stepv * 4.0, 0.0) * w4;
    out_color = color;
}
