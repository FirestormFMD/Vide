#version 450

layout(set = 0, binding = 0) uniform Scene {
    mat4 mvp;
    mat4 model;
    vec4 key_dir;
    vec4 fill_dir;
    vec4 albedo;
    vec4 params;
} scene;

layout(set = 0, binding = 1) uniform sampler2D albedo_map;

layout(location = 0) in vec3 v_normal;
layout(location = 1) in vec2 v_uv;
layout(location = 2) in vec3 v_world;
layout(location = 0) out vec4 out_color;

vec3 srgb_encode(vec3 c) {
    return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c));
}

void main() {
    vec3 normal = normalize(v_normal);
    if (scene.params.z > 0.5) {
        normal = normalize(cross(dFdx(v_world), dFdy(v_world)));
    }
    vec3 base = scene.albedo.rgb;
    float alpha = scene.albedo.a;
    if (scene.params.y > 0.5) {
        vec4 texel = texture(albedo_map, v_uv);
        base *= texel.rgb;
        alpha *= texel.a;
    }
    vec3 key = normalize(scene.key_dir.xyz);
    vec3 fill = normalize(scene.fill_dir.xyz);
    float ndot_key = max(dot(normal, key), 0.0);
    float ndot_fill = max(dot(normal, fill), 0.0);
    float light = scene.params.x + 0.75 * ndot_key + 0.35 * ndot_fill;
    vec3 lit = clamp(base * light, 0.0, 1.0);
    out_color = vec4(srgb_encode(lit) * alpha, alpha);
}
