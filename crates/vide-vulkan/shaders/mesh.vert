#version 450

layout(location = 0) in vec3 in_position;
layout(location = 1) in vec3 in_normal;
layout(location = 2) in vec2 in_uv;

layout(set = 0, binding = 0) uniform Scene {
    mat4 mvp;
    mat4 model;
    vec4 key_dir;
    vec4 fill_dir;
    vec4 albedo;
    vec4 params; // ambient, textured, flat, unused
} scene;

layout(location = 0) out vec3 v_normal;
layout(location = 1) out vec2 v_uv;
layout(location = 2) out vec3 v_world;

void main() {
    vec4 world = scene.model * vec4(in_position, 1.0);
    v_world = world.xyz;
    v_normal = mat3(scene.model) * in_normal;
    v_uv = in_uv;
    gl_Position = scene.mvp * vec4(in_position, 1.0);
}
