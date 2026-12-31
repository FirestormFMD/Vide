// Shared declarations for the instanced 2D pipeline.
// The layouts here must match `src/batch.rs`.

const uint KIND_QUAD = 0u;
const uint KIND_SHADOW = 1u;
const uint KIND_MASK = 2u;
const uint KIND_IMAGE = 3u;
const uint KIND_VIDEO = 4u;

const uint FILL_SOLID = 0u;
const uint FILL_LINEAR = 1u;
const uint FILL_RADIAL = 2u;

struct Instance {
    vec4 rect;     // x, y, width, height in physical pixels
    vec4 radii;    // top left, top right, bottom right, bottom left
    vec4 color;    // premultiplied fill, shadow or tint
    vec4 color2;   // quad: border color. shadow: caster rect
    vec4 params;   // gradient geometry, source texels, or shadow sigma
    vec4 params2;  // quad: border width. image: 1 for masks. shadow: caster radii
    uvec4 ids;     // kind, fill kind or texture slot, stops, clip + 1
};

layout(std430, set = 1, binding = 0) readonly buffer Instances {
    Instance instances[];
};

layout(push_constant) uniform Push {
    vec2 viewport;
    uint srgb_target;
} push;
