#version 450

layout(set = 0, binding = 0) uniform Scene {
    mat4 mvp;
    mat4 model;
    vec4 key_dir;
    vec4 fill_dir;
    vec4 albedo;
    vec4 params;
} scene;

layout(location = 0) out vec4 out_color;

void main() {
    out_color = vec4(scene.albedo.rgb, 1.0);
}
