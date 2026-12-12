#version 440
// Liquid Glass (GlassPane.qml; the owner, Dec 12, 2026): one pass over the surface.
//   - refraction: near the rim the wallpaper is sampled from further out along the edge's normal, growing smoothly
//     over the outer `edge` pixels like a thick glass edge, with a hair of colour split;
//   - the blur of what's behind, as strong as Settings > Personalization > Glass > Blur (the wallpaper here; on
//     Firebox the compositor blurs the real windows behind and this pass keeps the lens, veil and rim);
//   - adaptive contrast: the veil darkens over a bright backdrop and lightens over a dark one, so words stay
//     readable, while the glass stays light and clear;
//   - the specular rim: bright where the edge faces the top-left light, fainter bottom-right, a soft glow inside;
//   - the rounded shape itself, antialiased (premultiplied alpha).
// Built to glass.frag.qsb by tools/build-glass-shaders.sh (qsb), the file GlassPane.qml loads.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;      // the surface, in pixels
    float margin;   // the backdrop texture reaches this far past every side, in pixels
    float rad;      // corner radius
    float edge;     // how wide the refracting rim is
    float strength; // how far the rim bends the backdrop, in pixels
    float blur;     // blur radius, in pixels (0: clear)
    float dark;     // 1 in dark mode
    float veil;     // the base veil (4-10 %), more for a window's body
    float tint;     // 1: tint the veil with the accent
    float through;  // 1: on Firebox: the real windows show through (Firebox blurs them); only the veil and rim here
    vec4 accent;
};
layout(binding = 1) uniform sampler2D src;

float sdf(vec2 p) {
    vec2 c = size * 0.5;
    vec2 q = abs(p - c) - (c - vec2(rad));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

vec4 back(vec2 p, float lod) {
    // lod: a smaller copy of the backdrop (its mip levels) for a wide blur at the cost of a narrow one
    return texture(src, (p + vec2(margin)) / (size + vec2(2.0 * margin)), lod);
}

// The blur (Settings > Personalization > Glass > Blur: `blur` pixels, 0 = clear): 9 taps, read from a smaller copy of
// the backdrop the wider it gets, so a frosted blur stays smooth and costs the same as a light one.
vec4 blurred(vec2 p) {
    if (blur < 0.25) return back(p, 0.0);
    float lod = max(0.0, log2(blur / 3.0));
    float b = blur * 0.5;
    vec4 s = back(p, lod) * 0.2;
    s += back(p + vec2( b,  b), lod) * 0.1;
    s += back(p + vec2(-b,  b), lod) * 0.1;
    s += back(p + vec2( b, -b), lod) * 0.1;
    s += back(p + vec2(-b, -b), lod) * 0.1;
    s += back(p + vec2(2.0 * b, 0.0), lod) * 0.1;
    s += back(p - vec2(2.0 * b, 0.0), lod) * 0.1;
    s += back(p + vec2(0.0, 2.0 * b), lod) * 0.1;
    s += back(p - vec2(0.0, 2.0 * b), lod) * 0.1;
    return s;
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    float d = sdf(p);
    float inside = -d;                                   // distance in from the rim
    vec2 e = vec2(1.0, 0.0);
    vec2 n = normalize(vec2(sdf(p + e.xy) - sdf(p - e.xy), sdf(p + e.yx) - sdf(p - e.yx)) + vec2(1e-5));
    float t = clamp(1.0 - inside / max(edge, 1.0), 0.0, 1.0);
    float bend = strength * t * t;                       // smooth: nothing in the middle, most at the rim

    float tl = max(0.0, dot(n, normalize(vec2(-1.0, -1.0))));
    float br = max(0.0, dot(n, normalize(vec2(1.0, 1.0))));
    float rimBand = smoothstep(1.8, 0.0, inside);
    float a = clamp(0.5 - d, 0.0, 1.0);                  // the rounded shape, antialiased

    if (through > 0.5) {
        // Firebox draws the blurred windows behind; this pass adds the veil, the rim and the glow (premultiplied)
        vec3 vc = tint > 0.5 ? accent.rgb : (dark > 0.5 ? vec3(0.04, 0.04, 0.07) : vec3(1.0));
        float va = clamp(veil + 0.06, 0.0, 0.9);
        float glow = rimBand * (0.18 + 0.75 * tl + 0.35 * br) + exp(-inside / 7.0) * 0.06;
        vec3 c = vc * va * (1.0 - glow) + vec3(1.0) * glow;
        float al = clamp(va + glow * (1.0 - va), 0.0, 1.0);
        fragColor = vec4(clamp(c, 0.0, 1.0) * a, al * a) * qt_Opacity;
        return;
    }

    // refraction with a hair of colour split at the rim
    vec3 col;
    col.r = blurred(p + n * bend * 1.06).r;
    col.g = blurred(p + n * bend).g;
    col.b = blurred(p + n * bend * 0.94).b;

    // adaptive contrast from the backdrop's brightness under the middle of this spot
    float lum = dot(col, vec3(0.299, 0.587, 0.114));
    vec3 veilCol = tint > 0.5 ? accent.rgb : (dark > 0.5 ? vec3(0.04, 0.04, 0.07) : vec3(1.0));
    float veilA = veil + (dark > 0.5 ? max(0.0, lum - 0.55) * 0.35 : max(0.0, 0.45 - lum) * 0.35);
    col = mix(col, veilCol, clamp(veilA, 0.0, 0.9));
    col = col * 1.03 + 0.025;                            // light and clear, never a grey film

    // the specular rim and the soft glow inside
    col += vec3(1.0) * rimBand * (0.18 + 0.75 * tl + 0.35 * br);
    col += vec3(1.0) * exp(-inside / 7.0) * 0.06;

    fragColor = vec4(clamp(col, 0.0, 1.0) * a, a) * qt_Opacity;
}
