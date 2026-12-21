// Hearth Forge: the finished model itself (model.glb, every face with its own textures), drawn on the graphics card
// (full.rs). The camera is the viewport's own (view3d.rs project): the same turn, zoom, pan and perspective, so the
// floor, the rig and the dragging drawn by the canvas under it line up.

struct U {
    cam: vec4f,    // yaw, pitch, zoom, look (0 real, 1 clay, 2 shape)
    view: vec4f,   // width, height (points), pan x, pan y
    light: vec4f,  // the light's colour (linear), how strong
    has: vec4f,    // a colour map, a metal/roughness map, a normal map, the target is sRGB
    factor: vec4f, // the material's base colour
    mr: vec4f,     // metal, roughness
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var t_base: texture_2d<f32>;
@group(0) @binding(3) var t_mr: texture_2d<f32>;
@group(0) @binding(4) var t_nrm: texture_2d<f32>;

struct VIn {
    @location(0) pos: vec3f,
    @location(1) nrm: vec3f,
    @location(2) uv: vec2f,
    @location(3) col: vec4f,
};

struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) nrm: vec3f,
    @location(1) uv: vec2f,
    @location(2) col: vec4f,
    @location(3) vpos: vec3f,
};

// model space (one unit tall, on its floor) to the camera's, as view3d.rs's project turns it
fn turn(p: vec3f) -> vec3f {
    let sy = sin(u.cam.x);
    let cy = cos(u.cam.x);
    let sp = sin(u.cam.y);
    let cp = cos(u.cam.y);
    let x = p.x * cy + p.z * sy;
    let z0 = -p.x * sy + p.z * cy;
    let y = p.y * cp - z0 * sp;
    let z = p.y * sp + z0 * cp;
    return vec3f(x, y, z);
}

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let q = turn(vec3f(v.pos.x, v.pos.y - 0.5, v.pos.z));
    let dist = 3.2;
    let w = max(dist - q.z, 0.3) / dist;
    let f0 = u.view.y * 0.42 * u.cam.z;
    let cx = 2.0 * (q.x * f0 + u.view.z * w) / u.view.x;
    let cy = -0.04 * w + 2.0 * (q.y * f0 - u.view.w * w) / u.view.y;
    let d = clamp((dist - q.z) / 6.4, 0.0, 1.0);
    o.clip = vec4f(cx, cy, d * w, w);
    o.nrm = turn(v.nrm);
    o.uv = v.uv;
    o.col = v.col;
    o.vpos = q;
    return o;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4f {
    // every map read first (in uniform control flow), then chosen
    let tb = textureSample(t_base, samp, i.uv);
    let tmr = textureSample(t_mr, samp, i.uv);
    let tn = textureSample(t_nrm, samp, i.uv).xyz * 2.0 - vec3f(1.0);
    let dp1 = dpdx(i.vpos);
    let dp2 = dpdy(i.vpos);
    let duv1 = dpdx(i.uv);
    let duv2 = dpdy(i.uv);

    var n = normalize(i.nrm);
    // models come with either winding: the side facing the camera is lit
    if (n.z < 0.0) {
        n = -n;
    }
    // the normal map, on a frame worked out from the surface itself (no tangents needed)
    let t1 = cross(dp2, n) * duv1.x + cross(n, dp1) * duv2.x;
    let b1 = cross(dp2, n) * duv1.y + cross(n, dp1) * duv2.y;
    let k = inverseSqrt(max(max(dot(t1, t1), dot(b1, b1)), 1e-12));
    let bent = normalize(mat3x3f(t1 * k, b1 * k, n) * tn);
    if (u.has.z > 0.5 && u.cam.w < 0.5) {
        n = normalize(mix(n, bent, 0.85));
    }

    var base = i.col * u.factor;
    if (u.has.x > 0.5) {
        base = base * tb;
    }
    var metal = u.mr.x;
    var rough = u.mr.y;
    if (u.has.y > 0.5) {
        rough = rough * tmr.g;
        metal = metal * tmr.b;
    }
    if (u.cam.w > 0.5 && u.cam.w < 1.5) {
        base = vec4f(0.55, 0.24, 0.12, 1.0); // Clay
        metal = 0.0;
        rough = 0.8;
    } else if (u.cam.w > 1.5) {
        base = vec4f(0.55, 0.53, 0.51, 1.0); // Shape
        metal = 0.0;
        rough = 0.6;
    }

    let l = normalize(vec3f(-0.45, 0.65, 0.6));
    let e = vec3f(0.0, 0.0, 1.0);
    let h = normalize(l + e);
    let power = u.light.w;
    let diffuse = max(dot(n, l), 0.0) * 0.8 * power + 0.24;
    let shine = pow(max(dot(n, h), 0.0), mix(96.0, 6.0, clamp(rough, 0.0, 1.0)));
    let spec = shine * mix(0.05, 0.9, clamp(metal, 0.0, 1.0)) * (1.0 - 0.6 * rough) * power;
    let tint = mix(vec3f(1.0), base.rgb, metal);
    let rim = pow(1.0 - max(dot(n, e), 0.0), 3.0) * 0.12;
    var c = base.rgb * u.light.rgb * diffuse * (1.0 - 0.55 * metal) + tint * u.light.rgb * spec + vec3f(rim);
    if (u.has.w < 0.5) {
        c = pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.2));
    }
    return vec4f(c, 1.0);
}
