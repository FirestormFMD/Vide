#version 450

layout(location = 0) in vec3 in_position;

layout(set = 0, binding = 0) uniform Scene {
    mat4 mvp;
    mat4 model;
    vec4 key_dir;
    vec4 fill_dir;
    vec4 albedo;
    vec4 params;
} scene;

void main() {
    gl_Position = scene.mvp * vec4(in_position, 1.0);
}
