#version 450
#extension GL_GOOGLE_include_directive : require
#extension GL_EXT_nonuniform_qualifier : require
#include "quad.glsl"

layout(set = 0, binding = 0) uniform sampler2D textures[];

struct Stop {
    vec4 color;
    vec4 offset; // x holds the offset
};

struct Clip {
    vec4 rect;
    vec4 radii;
    uvec4 link; // x holds the parent clip + 1, or 0
};

layout(std430, set = 1, binding = 1) readonly buffer Stops {
    Stop stops[];
};

layout(std430, set = 1, binding = 2) readonly buffer Clips {
    Clip clips[];
};

layout(location = 0) flat in uint v_index;
layout(location = 0) out vec4 out_color;

float pick_radius(vec2 p, vec4 radii) {
    if (p.x < 0.0) {
        return p.y < 0.0 ? radii.x : radii.w;
    }
    return p.y < 0.0 ? radii.y : radii.z;
}

// Signed distance from `p` to a rounded rectangle; negative inside.
float rounded_rect(vec2 p, vec4 rect, vec4 radii) {
    vec2 half_size = rect.zw * 0.5;
    vec2 q = p - (rect.xy + half_size);
    float r = pick_radius(q, radii);
    vec2 d = abs(q) - half_size + r;
    return min(max(d.x, d.y), 0.0) + length(max(d, 0.0)) - r;
}

float coverage(float distance) {
    return clamp(0.5 - distance, 0.0, 1.0);
}

vec4 gradient(float t, uint packed) {
    uint first = packed & 0xFFFFFFu;
    uint count = packed >> 24;
    vec4 color = stops[first].color;
    float prev = stops[first].offset.x;
    for (uint i = 1u; i < count; i++) {
        float next = stops[first + i].offset.x;
        vec4 next_color = stops[first + i].color;
        if (t < next) {
            if (t <= prev) {
                return color;
            }
            return mix(color, next_color, (t - prev) / (next - prev));
        }
        color = next_color;
        prev = next;
    }
    return color;
}

// Gaussian-blurred rounded rectangle, after Evan Wallace's approximation.
float gaussian(float x, float sigma) {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (2.5066283 * sigma);
}

vec2 erf2(vec2 x) {
    vec2 s = sign(x);
    vec2 a = abs(x);
    x = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
    x *= x;
    return s - s / (x * x);
}

float shadow_x(float x, float y, float sigma, float r, vec2 half_size) {
    float delta = min(half_size.y - r - abs(y), 0.0);
    float curved = half_size.x - r + sqrt(max(0.0, r * r - delta * delta));
    vec2 integral = 0.5 + 0.5 * erf2((x + vec2(-curved, curved)) * (0.70710678 / sigma));
    return integral.y - integral.x;
}

float shadow(vec2 p, vec4 rect, vec4 radii, float sigma) {
    if (sigma < 0.25) {
        return coverage(rounded_rect(p, rect, radii));
    }
    vec2 half_size = rect.zw * 0.5;
    vec2 q = p - (rect.xy + half_size);
    float r = min(pick_radius(q, radii), min(half_size.x, half_size.y));
    float start = clamp(-3.0 * sigma, q.y - half_size.y, q.y + half_size.y);
    float end = clamp(3.0 * sigma, q.y - half_size.y, q.y + half_size.y);
    float step_size = (end - start) / 6.0;
    float y = start + step_size * 0.5;
    float value = 0.0;
    for (int i = 0; i < 6; i++) {
        value += shadow_x(q.x, q.y - y, sigma, r, half_size) * gaussian(y, sigma) * step_size;
        y += step_size;
    }
    return clamp(value, 0.0, 1.0);
}

vec4 sample_texture(uint slot, vec2 uv) {
    return textureLod(textures[nonuniformEXT(slot)], uv, 0.0);
}

vec3 srgb_to_linear(vec3 c) {
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}

void main() {
    Instance inst = instances[v_index];
    vec2 p = gl_FragCoord.xy;
    uint kind = inst.ids.x;
    vec4 color;

    if (kind == KIND_QUAD) {
        float outer = coverage(rounded_rect(p, inst.rect, inst.radii));
        vec4 fill = inst.color;
        if (inst.ids.y == FILL_LINEAR) {
            fill = gradient(dot(p - inst.params.xy, inst.params.zw), inst.ids.z);
        } else if (inst.ids.y == FILL_RADIAL) {
            fill = gradient(length((p - inst.params.xy) * inst.params.zw), inst.ids.z);
        }
        float border = inst.params2.x;
        if (border > 0.0) {
            vec4 inner_rect = vec4(inst.rect.xy + border, inst.rect.zw - 2.0 * border);
            float inner = 0.0;
            if (inner_rect.z > 0.0 && inner_rect.w > 0.0) {
                inner = coverage(rounded_rect(p, inner_rect, max(inst.radii - border, 0.0)));
            }
            vec4 ring = inst.color2 + fill * (1.0 - inst.color2.a);
            fill = mix(ring, fill, inner);
        }
        color = fill * outer;
    } else if (kind == KIND_SHADOW) {
        float value = shadow(p, inst.rect, inst.radii, inst.params.x);
        if (inst.ids.y == 1u) {
            // Inset: keep the blurred hole inside the caster.
            float inside = coverage(rounded_rect(p, inst.color2, inst.params2));
            color = inst.color * inside * (1.0 - value);
        } else {
            value *= 1.0 - coverage(rounded_rect(p, inst.color2, inst.params2));
            color = inst.color * value;
        }
    } else if (kind == KIND_MASK) {
        ivec2 texel = ivec2(inst.params.xy + floor(p - inst.rect.xy));
        float mask = texelFetch(textures[nonuniformEXT(inst.ids.y)], texel, 0).r;
        color = inst.color * mask;
    } else if (kind == KIND_VIDEO) {
        vec2 local = (p - inst.rect.xy) / inst.rect.zw;
        vec2 y_uv = clamp(local, vec2(0.0), vec2(1.0));
        float y = textureLod(textures[nonuniformEXT(inst.ids.y)], y_uv, 0.0).r;
        vec2 chroma = textureLod(textures[nonuniformEXT(inst.ids.z)], y_uv, 0.0).rg;
        if (inst.params2.x > 0.5) {
            y = (y - 16.0 / 255.0) * (255.0 / 219.0);
            chroma = (chroma - 128.0 / 255.0) * (255.0 / 224.0);
        } else {
            chroma -= 0.5;
        }
        vec3 rgb;
        if (inst.params2.y > 0.5) {
            rgb = vec3(
                y + 1.5748 * chroma.y,
                y - 0.1873 * chroma.x - 0.4681 * chroma.y,
                y + 1.8556 * chroma.x);
        } else {
            rgb = vec3(
                y + 1.4020 * chroma.y,
                y - 0.3441 * chroma.x - 0.7141 * chroma.y,
                y + 1.7720 * chroma.x);
        }
        color = vec4(clamp(rgb, 0.0, 1.0), 1.0) * inst.color.a;
        color.rgb *= color.a;
        color *= coverage(rounded_rect(p, inst.rect, inst.radii));
    } else {
        vec2 size = vec2(textureSize(textures[nonuniformEXT(inst.ids.y)], 0));
        vec2 local = (p - inst.rect.xy) / inst.rect.zw;
        // Stay inside the source region so neighbors in an atlas never bleed in.
        vec2 texel = clamp(
            inst.params.xy + local * inst.params.zw,
            inst.params.xy + 0.5,
            inst.params.xy + inst.params.zw - 0.5);
        vec4 sampled = sample_texture(inst.ids.y, texel / size);
        if (inst.params2.x > 0.0) {
            sampled = vec4(sampled.r);
        }
        color = sampled * inst.color;
        color *= coverage(rounded_rect(p, inst.rect, inst.radii));
    }

    uint clip = inst.ids.w;
    while (clip != 0u && color.a > 0.0) {
        Clip c = clips[clip - 1u];
        color *= coverage(rounded_rect(p, c.rect, c.radii));
        clip = c.link.x;
    }

    if (push.srgb_target != 0u) {
        color.rgb = srgb_to_linear(color.rgb);
    }
    out_color = color;
}
