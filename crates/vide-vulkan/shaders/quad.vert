#version 450
#extension GL_GOOGLE_include_directive : require
#include "quad.glsl"

layout(location = 0) flat out uint v_index;

void main() {
    Instance inst = instances[gl_InstanceIndex];
    uint kind = inst.ids.x;

    // Leave room for antialiasing or blur outside the shape.
    float margin = 1.0;
    if (kind == KIND_MASK) {
        margin = 0.0;
    } else if (kind == KIND_SHADOW) {
        margin = ceil(inst.params.x * 3.0) + 1.0;
    }

    vec2 corner = vec2(gl_VertexIndex & 1, (gl_VertexIndex >> 1) & 1);
    vec2 lo = inst.rect.xy - margin;
    vec2 hi = inst.rect.xy + inst.rect.zw + margin;
    vec2 pos = mix(lo, hi, corner);

    v_index = gl_InstanceIndex;
    gl_Position = vec4(pos / push.viewport * 2.0 - 1.0, 0.0, 1.0);
}
