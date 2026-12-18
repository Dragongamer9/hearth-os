// Liquid Glass for Hearth's Rust apps (hearth_ui::glass).
//
// Adapted from rust-glass (https://github.com/MasterKPG/rust-glass, crates/rust-glass/src/gpu/glass.wgsl and
// common.wgsl), Copyright (c) 2026 Mohammad Amara, used under the MIT License (see THIRD-PARTY.md in this folder).
// Kept from it: the squircle outline (sd_squircle), the smooth union that fuses shapes like drops (field), the bevel
// lens with its inner, outer and pinch bends (lens), colour dispersion through the multi-sample (red bends more than
// blue), the face's vibrancy and range, the tint that follows the light, the directional inner shade and glow, the dark
// line and the specular rim, the press light, and the shadow that takes the colour of the light through the body.
//
// What's different here, and why: rust-glass bends a texture of everything drawn behind the glass (and blurs it with
// downscaled copies of it). In an app drawn by iced (stock iced 0.14 on wgpu) a widget can't read what was drawn
// before it: the window's surface is only a render target. So the backdrop is drawn by this same shader, from shapes
// the widget hands it (scene()): the window's own background and light, and the widget's own parts under the glass
// (a slider's track and fill, the Glass preview's stripes, the tab bar under its selection: glass over glass). Its
// blur is worked out from the shapes' outlines (softened by the radius), the same result as rust-glass's mipmaps for
// these shapes, with no extra textures or passes. What lies behind the window itself is blurred by Firebox.
//
// Coordinates: physical pixels from the top left of the primitive (the widget plus room for its shadow), y down.

struct Shape {
    r: vec4f,    // center.xy, half size.xy
    k: vec4f,    // corner radius.xy, superellipse power, unused
    tint: vec4f, // colour of this part of the glass (a: strength)
};

struct Back {
    r: vec4f,    // center.xy, half size.xy
    k: vec4f,    // corner radius.xy, power, kind (0: a filled shape of the scene, 1: the lower glass)
    c: vec4f,    // colour (a: opacity)
};

struct U {
    frame: vec4f, // primitive size.xy (px), pixels per point, 1 when the target stores sRGB
    light: vec4f, // unit vector to the light.xy, quality (0 full, 1 light), body opacity of the window's glass
    bg0: vec4f,   // the window's background at the top (rgba)
    bg1: vec4f,   // and at the bottom
    amb: vec4f,   // a soft light in the background: center.xy, radius, strength
    ambc: vec4f,  // its colour
    o0: vec4f,    // inner_amount, inner_height, outer_amount, outer_height
    o1: vec4f,    // dispersion, blur, magnify, opacity
    o2: vec4f,    // face_lo, face_hi, saturation, light_bend
    o3: vec4f,    // rim, rim_width, dark_edge, light_spill
    o4: vec4f,    // inner_glow, inner_shadow, brightness, rim_base
    o5: vec4f,    // pinch, pinch_width, origin.xy (center of magnification)
    o6: vec4f,    // shadow, shadow_radius, shadow_y, shadow_tint
    o7: vec4f,    // glow_pos.xy, glow, glow_radius
    o8: vec4f,    // sideways, corner dispersion, darkness (0 light glass, 1 dark), tint follow
    cnt: vec4f,   // glass shapes, backdrop shapes, fuse (px), 1 paints the backdrop outside the glass too
    low: vec4f,   // the lower glass: tint strength, rim, blur (px), unused
    shapes: array<Shape, 6>,
    backs: array<Back, 12>,
};

@group(0) @binding(0) var<uniform> u: U;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) p: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let c = vec2f(f32(vi & 1u), f32((vi >> 1u) & 1u));
    var o: VOut;
    o.pos = vec4f(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0);
    o.p = c * u.frame.xy;
    return o;
}

// ---------------------------------------------------------------- shapes (rust-glass common.wgsl)

// Signed distance and outward normal of a rounded rectangle with continuous curvature corners (a superellipse of
// exponent n). x = distance, yz = normal.
fn sd_squircle(p: vec2f, half: vec2f, r_in: vec2f, n: f32) -> vec3f {
    let r = max(min(r_in, half), vec2f(0.001));
    let s = select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0));
    let q = abs(p) - (half - r);
    if (q.x > 0.0 && q.y > 0.0) {
        let uu = q / r;
        let l = pow(pow(uu.x, n) + pow(uu.y, n), 1.0 / n);
        let k = pow(l, 1.0 - n);
        let g = vec2f(pow(uu.x, n - 1.0), pow(uu.y, n - 1.0)) * k / r;
        let gl = max(length(g), 1e-5);
        return vec3f((l - 1.0) / gl, s * g / gl);
    }
    let e = q - r;
    if (e.x > e.y) {
        return vec3f(e.x, s.x, 0.0);
    }
    return vec3f(e.y, 0.0, s.y);
}

fn edge_aa(d: f32) -> f32 {
    return smoothstep(0.72, -0.72, d);
}

fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.299, 0.587, 0.114));
}

fn vibrance(c: vec3f, s: f32) -> vec3f {
    return max(mix(vec3f(luma(c)), c, s), vec3f(0.0));
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

// ---------------------------------------------------------------- the backdrop

fn back_d(i: i32, q: vec2f) -> f32 {
    let b = u.backs[i];
    return sd_squircle(q - b.r.xy, b.r.zw, b.k.xy, b.k.z).x;
}

// What lies under the glass at q, blurred by about r pixels: the window's background and its light, the widget's own
// shapes on the lower glass (glass over glass). Straight (not premultiplied) rgba.
fn scene(q: vec2f, r: f32) -> vec4f {
    return scene_k(q, r, true);
}

// `keep_bg` false: the shapes only (alpha 0 where there are none), for painting a widget's own parts beside its glass
// without covering what the app drew around it.
fn scene_k(q: vec2f, r: f32, keep_bg: bool) -> vec4f {
    let t = clamp(q.y / max(u.frame.y, 1.0), 0.0, 1.0);
    var c = mix(u.bg0, u.bg1, t);
    if (!keep_bg) {
        c.a = 0.0;
    }
    if (u.amb.w > 0.0) {
        let dq = (q - u.amb.xy) / max(u.amb.z, 1.0);
        c = vec4f(mix(c.rgb, u.ambc.rgb, u.amb.w * exp(-dot(dq, dq))), c.a);
    }
    // A blur of r pixels widens each outline into a soft ramp (what a Gaussian does to a hard edge).
    let w = max(0.72 * u.frame.z, r * 0.9);
    let n = i32(u.cnt.y);
    // The glass underneath first (glass over glass): frosted, tinted and with a rim of its own, shaded simply, as it
    // is what the upper glass bends. The filled shapes (a selection's shade, a track) lie on it.
    for (var i = 0; i < n; i++) {
        let b = u.backs[i];
        if (b.k.w < 0.5) {
            continue;
        }
        let f = sd_squircle(q - b.r.xy, b.r.zw, b.k.xy, b.k.z);
        let lw = max(w, u.low.z * 0.6);
        let a = smoothstep(lw, -lw, f.x);
        let body = mix(c.rgb, b.c.rgb, u.low.x);
        let depth = max(-f.x, 0.0);
        let rim = u.low.y * gauss(depth / max(1.4 * u.frame.z, r * 0.5 + 0.7)) * (0.55 + 0.45 * max(dot(f.yz, u.light.xy), 0.0));
        c = vec4f(mix(c.rgb, mix(body, vec3f(1.0), rim), a), max(c.a, a * b.c.a));
    }
    for (var i = 0; i < n; i++) {
        let b = u.backs[i];
        if (b.k.w > 0.5) {
            continue;
        }
        let a = smoothstep(w, -w, back_d(i, q)) * b.c.a;
        c = vec4f(mix(c.rgb, b.c.rgb, a), max(c.a, a));
    }
    return c;
}

fn sample_bg(p: vec2f, r: f32) -> vec3f {
    return scene(p, r).rgb;
}

// ---------------------------------------------------------------- the glass (rust-glass glass.wgsl)

struct Field {
    d: f32,
    n: vec2f,
    tint: vec4f,
    half: f32,
};

fn shape_sd(i: i32, p: vec2f) -> vec3f {
    let s = u.shapes[i];
    return sd_squircle(p - s.r.xy, s.r.zw, s.k.xy, s.k.z);
}

// Union of the shapes with a smooth minimum, so nearby shapes merge like drops of liquid.
fn field(p: vec2f) -> Field {
    let k = max(u.cnt.z, 0.001);
    let f0 = shape_sd(0, p);
    var f: Field;
    f.d = f0.x;
    f.n = f0.yz;
    f.tint = u.shapes[0].tint;
    f.half = min(u.shapes[0].r.z, u.shapes[0].r.w);
    let n = i32(u.cnt.x);
    for (var i = 1; i < n; i++) {
        let b = shape_sd(i, p);
        let t = clamp(0.5 + 0.5 * (b.x - f.d) / k, 0.0, 1.0);
        f.n = mix(b.yz, f.n, t);
        f.tint = mix(u.shapes[i].tint, f.tint, t);
        f.half = mix(min(u.shapes[i].r.z, u.shapes[i].r.w), f.half, t);
        f.d = mix(b.x, f.d, t) - k * t * (1.0 - t);
    }
    f.n = f.n / max(length(f.n), 1e-4);
    return f;
}

fn field_d(p: vec2f) -> f32 {
    let k = max(u.cnt.z, 0.001);
    var d = shape_sd(0, p).x;
    let n = i32(u.cnt.x);
    for (var i = 1; i < n; i++) {
        let b = shape_sd(i, p).x;
        let t = clamp(0.5 + 0.5 * (b - d) / k, 0.0, 1.0);
        d = mix(b, d, t) - k * t * (1.0 - t);
    }
    return d;
}

// Profile of a quarter circle bevel: 1 at the rim, falling steeply to 0 at the end of the curved part.
fn bevel(t: f32) -> f32 {
    let v = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(max(1.0 - v * v, 0.0));
}

// Displacement along the outward normal at `depth` pixels below the outline. `w` widens the curved part for one colour.
fn lens(depth: f32, side: f32, w: f32) -> f32 {
    let wide = clamp(1.0 + 1.5 * w, 0.4, 3.0);
    var d = u.o0.z * bevel(depth / max(u.o0.w, 0.5))
        - u.o0.x * mix(1.0, side, u.o8.x) * bevel(depth / max(u.o0.y * wide, 0.5));
    if (u.o5.x > 0.0) {
        let h = sin(3.14159265 * clamp(depth / max(u.o5.y, 1.0), 0.0, 1.0));
        d += u.o5.x * (1.0 + 0.3 * w) * mix(1.0, 1.0 - side, u.o8.x) * h * h;
    }
    return d;
}

fn to_target(c: vec4f) -> vec4f {
    // c is premultiplied sRGB; an sRGB target wants it linear (the exact sRGB curve: a plain 2.2 power darkens the
    // dark looks' colours, as CI's first pictures showed).
    if (u.frame.w > 0.5 && c.a > 0.0) {
        let s = clamp(c.rgb / c.a, vec3f(0.0), vec3f(1.0));
        let lin = select(pow((s + 0.055) / 1.055, vec3f(2.4)), s / 12.92, s <= vec3f(0.04045));
        return vec4f(lin * c.a, c.a);
    }
    return c;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4f {
    let p = in.p;
    let ppp = u.frame.z;
    let full = u.light.z < 0.5;
    let f = field(p);
    let d = f.d;
    let n = f.n;
    let cov = edge_aa(d);
    let op = u.o1.w;

    // The widget's own backdrop where it shows (a slider's track beside the thumb): 1 with the background, 2 its
    // shapes only.
    var base = vec4f(0.0);
    if (u.cnt.w > 0.5 && cov < 1.0) {
        let s = scene_k(p, 0.0, u.cnt.w < 1.5);
        base = vec4f(s.rgb * s.a, s.a);
    }

    // Shadow, under the glass and tinted by the light that passed through it.
    var under = vec4f(0.0);
    if (cov < 1.0 && u.o6.x > 0.001) {
        let ds = field_d(p - vec2f(0.0, u.o6.z));
        let soft = 1.0 / (1.0 + exp(ds / max(u.o6.y * 0.38, 0.5)));
        let contact = exp(-max(d, 0.0) / (1.2 * ppp)) * min(u.o3.z, 0.3) * 0.30;
        let a = clamp(u.o6.x * soft + contact * op, 0.0, 1.0);
        var rgb = vec3f(0.0);
        if (u.o6.w > 0.0 && a > 0.004 && full) {
            // Light that crossed the body: from the middle, widely spread.
            let q = p - n * (max(d, 0.0) + f.half * 0.95);
            let spread = max(f.half * 1.6, 10.0 * ppp);
            let bg = vibrance(sample_bg(mix(q, u.o5.zw, 0.55), spread), 2.4);
            rgb = min(bg * bg * 1.05, vec3f(1.0)) * u.o6.w;
        }
        under = vec4f(rgb * a, a);
    }
    var below = under + base * (1.0 - under.a);

    if (cov <= 0.0) {
        return to_target(below);
    }

    let depth = max(-d, 0.0);
    let cb = cos(u.o2.w);
    let sb = sin(u.o2.w);
    let light = vec2f(u.light.x * cb - u.light.y * sb, u.light.x * sb + u.light.y * cb);
    let facing = dot(n, light);
    let near = max(facing, 0.0);
    let far = max(-facing, 0.0);

    // Lens. Dispersion flips on the far side, where light leaves the body.
    let even = mix(1.0, -0.55, smoothstep(0.0, 0.5, far));
    let disp = u.o1.x * even * (1.0 - u.o8.y);
    let corner = u.o1.x * 2.0 * n.x * n.y * u.o8.y;
    let origin = u.o5.zw;
    let pb = origin + (p - origin) / max(u.o1.z, 0.05);
    let side = n.x * n.x * n.x * n.x;
    let shift = lens(depth, side, 0.0);
    let foot = abs(1.0 - lens(depth + 0.5, side, 0.0) + lens(max(depth - 0.5, 0.0), side, 0.0));
    // The rim of real glass stays clearer than its body.
    var blur = u.o1.y * mix(0.45, 1.0, smoothstep(0.0, max(u.o0.y, 1.0), depth));

    var c: vec3f;
    let spread = abs(shift * disp) + abs(corner) * 4.0 * step(depth, max(u.o5.y, u.o0.y));
    if (full && blur < 3.0 && (spread > 0.35 || foot > 1.3)) {
        var sum = vec3f(0.0);
        var wsum = vec3f(0.0);
        let rr = max(select(blur, 0.0, blur < 1.2), min(foot * 0.09, 2.0));
        let steps = select(8, 12, abs(corner) > 0.1);
        for (var i = 0; i < steps; i++) {
            let t = (f32(i) + 0.5) / f32(steps);
            let sub = (f32((i * 5 + 2) % steps) + 0.5) / f32(steps) - 0.5;
            let w = max(vec3f(1.0) - abs(vec3f(t) - vec3f(0.0, 0.5, 1.0)) * 1.9, vec3f(0.0));
            let hue = 1.0 - 2.0 * t;
            let k = lens(max(depth + sub, 0.0), side, corner * hue) * (1.0 + disp * hue) - sub;
            sum += sample_bg(pb + n * k, rr) * w;
            wsum += w;
        }
        c = sum / wsum;
    } else {
        blur = max(blur, min((foot - 1.0) * 0.4, 6.0));
        if (full && spread > 0.35) {
            c.r = sample_bg(pb + n * shift * (1.0 + disp), blur).r;
            c.g = sample_bg(pb + n * shift, blur).g;
            c.b = sample_bg(pb + n * shift * (1.0 - disp), blur).b;
        } else {
            c = sample_bg(pb + n * shift, blur);
        }
    }

    // Light from the wider surroundings spills onto the edge.
    if (u.o3.w > 0.0 && full) {
        let e = u.o3.w * (1.0 - 0.5 * u.o8.z) * exp(-depth / max(u.o0.y * 0.8, 1.0));
        if (e > 0.008) {
            let q = p + n * (u.o0.y * 0.8 + 6.0 * ppp);
            c = mix(c, vibrance(sample_bg(q, 14.0 * ppp), 1.5), e);
        }
    }

    // Face: vibrancy, range compression, tint.
    c = vibrance(c, mix(1.0, u.o2.z, op));
    let lum = luma(c);
    let lo = mix(0.0, u.o2.x, op);
    let hi = mix(1.0, u.o2.y, op);
    c = vec3f(lo) + c * (hi - lo);
    let ta = f.tint.a * op;
    if (ta > 0.0) {
        // Coloured glass keeps its hue but follows the brightness behind it.
        let toned = f.tint.rgb * (0.86 + 0.26 * lum) + vec3f(0.05 * lum);
        c = mix(c, mix(f.tint.rgb, toned, u.o8.w), ta);
    }

    // Directional light: a soft shade on the near side, the light focused through the body on the far side.
    let body = max(min(f.half * 0.95, 34.0 * ppp), 1.0);
    let e = 1.0 - smoothstep(0.0, body, depth);
    c = c * (1.0 - u.o4.y * e * e * near * op);
    c = mix(c, vec3f(1.0), u.o4.x * e * e * far * op);

    // Dark line just inside the outline, in the colour of the whole body behind it.
    let sd = -d;
    let edge = gauss(max(sd - 0.18 * ppp, 0.0) / max(0.40 * ppp, 0.7));
    if (edge > 0.01 && u.o3.z > 0.0) {
        var body_c = c;
        if (full) {
            let q = mix(p - n * f.half, origin, 0.8);
            body_c = vibrance(sample_bg(q, max(f.half * 0.85, 6.0 * ppp)), 10.0);
        }
        let k = u.o3.z * edge * op * (1.0 - 0.92 * smoothstep(0.1, 0.8, far));
        c = mix(c, body_c * 0.5, k);
    }
    // The end of the glass: a soft band where the surface curves away.
    let band_w = max(min(u.o0.y * 0.55, f.half * 0.5), 2.0 * ppp);
    let band = 1.0 - smoothstep(0.0, band_w, depth);
    c = mix(c, vec3f(u.o8.z), band * band * mix(0.05, 0.0, u.o8.z) * op);

    // The specular rim: a fine line that fades softly into the body.
    let rw = max(u.o3.y, 0.9);
    let line = gauss((sd - rw * 0.55) / (rw * 0.68));
    let soft = exp(-max(sd, 0.0) / (rw * 3.2));
    let profile = 0.55 * line + 0.45 * soft * (1.0 - 0.5 * u.o8.z);
    let halo = exp(-depth / max(2.0 * ppp, 0.8)) * min(u.o4.x * 2.4, 0.6) * smoothstep(0.0, 0.5, far);
    let dir = (1.0 - 0.9 * u.o3.z) * pow(near, 1.6) + pow(far, 1.2);
    let key = u.o4.w + (1.0 - u.o4.w) * min(dir, 1.0);
    let rim_rgb = mix(vec3f(1.0), min(vibrance(c, 1.4) * 1.5 + 0.15, vec3f(1.0)), 0.25);
    let rim_a = clamp(u.o3.x * (key * profile + dir * halo), 0.0, 1.0) * op;
    c = mix(c, rim_rgb, rim_a);

    c = mix(c, vec3f(1.0), u.o4.z * op);

    // Press light: spreads from the touch through the body and catches the rim nearby.
    if (u.o7.z > 0.001) {
        let q = (p - u.o7.xy) / max(u.o7.w, 1.0);
        let w = u.o7.z * exp(-dot(q, q) * 1.6);
        c = mix(c, vec3f(1.0), clamp(w * mix(0.42, 0.30, u.o8.z) + w * profile * 0.6, 0.0, 1.0) * op);
    }

    // The glass's own opacity: the window's (see-through on Firebox, else 1), the rim always shows.
    let fade = smoothstep(0.0, 0.25, op);
    let a = cov * fade * max(u.light.w, rim_a);
    let glass = vec4f(clamp(c, vec3f(0.0), vec3f(1.0)) * a, a);
    return to_target(glass + below * (1.0 - a));
}
