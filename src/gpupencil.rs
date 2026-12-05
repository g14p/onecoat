// SPDX-License-Identifier: GPL-3.0-or-later
//! Pencil strokes drawn on the graphics card ("Use GPU for strokes" in Settings, off by default).
//!
//! The processor still works out each stroke's [Plan] (its segments and the numbers of its look,
//! quick); the card then draws every pixel of it with the same steps as [Plan::raster]: the two
//! passes of the lead, the look model or the deposit model, the soft saturation, then the pressed
//! paper's relief (two box blurs each way) and the colour, into an RGBA image read back for the
//! window to show like any other.
//!
//! Nothing here may bring the app down: whatever the card or its driver cannot do (no OpenGL 3 /
//! ES 3, a shader that does not compile, a framebuffer it cannot draw to, any GL error) gives an
//! `Err`, and the caller draws on the processor from then on. Large images are drawn in blocks, so
//! no single draw runs long enough for a driver to give up on it.
use crate::pencil::{Look, Plan};
use eframe::egui;
use eframe::glow::{self, HasContext};
use std::sync::Arc;

/// Pixels a side of a tile: the segments reaching into each tile are listed, and a pixel
/// measures only against its tile's.
const TILE: usize = 16;
/// Pixels a side of a block drawn at once.
const BLOCK: i32 = 512;
/// Texels a row of the long lists (segments' indices, the along table).
const ROW: usize = 4096;
/// Segments a row of the segment texture (4 texels each).
const SEG_ROW: usize = 1024;
/// Most octaves a noise may keep.
const OCTAVES: usize = 8;

/// The look's numbers, in the order the shader reads them.
fn look_values(l: &Look) -> Vec<(&'static str, f32)> {
    vec![
        ("streak_along", l.streak_along),
        ("streak_across", l.streak_across),
        ("tooth", l.tooth),
        ("streak_mix", l.streak_mix),
        ("press", l.press),
        ("max", l.max),
        ("grit", l.grit),
        ("core_from", l.core_from),
        ("core_to", l.core_to),
        ("photo", l.photo),
        ("paper", l.paper),
        ("paper_texel", l.paper_texel),
        ("uneven", l.uneven),
        ("uneven_size", l.uneven_size),
        ("dark_from", l.dark_from),
        ("dark_to", l.dark_to),
        ("fleck", l.fleck),
        ("fleck_size", l.fleck_size),
        ("glint", l.glint),
        ("glint_from", l.glint_from),
        ("photo_texel", l.photo_texel),
        ("overlap", l.overlap),
        ("fuzz", l.fuzz),
        ("knee", l.knee),
        ("physical", if l.physical { 1.0 } else { 0.0 }),
        ("load_from", l.load_from),
        ("load_to", l.load_to),
        ("reach_top", l.reach_top),
        ("reach_bottom", l.reach_bottom),
        ("reach_soft", l.reach_soft),
        ("face", l.face),
        ("deposit", l.deposit),
        ("smear", l.smear),
        ("sheen", l.sheen),
        ("blend", l.blend),
        ("shadow", l.shadow),
        ("lean", l.lean),
        ("cross", l.cross),
    ]
}

const VERTEX: &str = r#"
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// The coverage: [Plan::raster]'s `Frame::band`, `Shade::pixel` and `Shade::deposit`, per pixel.
const COVERAGE: &str = r#"
uniform highp sampler2D u_segs;
uniform highp sampler2D u_tiles;
uniform highp sampler2D u_list;
uniform highp sampler2D u_along;
uniform highp sampler2D u_grad;
uniform highp sampler2D u_grain;
uniform highp sampler2D u_photo;
uniform highp sampler2D u_paper;
uniform highp sampler2D u_tooth;
uniform float u_l[NLOOK];
uniform vec2 u_origin;
uniform float u_px;
uniform float u_gap;
uniform vec2 u_hand;
uniform float u_widths[33];
uniform float u_seed;
uniform float u_step;
uniform int u_nalong;
uniform vec2 u_streak[8];
uniform uint u_streak_seed[8];
uniform int u_nstreak;
uniform vec2 u_toothn[8];
uniform uint u_toothn_seed[8];
uniform int u_ntoothn;
uniform vec4 u_photo_lod;
uniform vec4 u_paper_lod;
uniform vec4 u_grain_lod;
uniform vec4 u_tooth_lod;
out vec4 o;

float sstep(float e0, float e1, float x) {
    float t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

float pgrad(int i, int j, uint sh, float dx, float dy) {
    uint h = (uint(i) * 0x8DA6B343u) ^ (uint(j) * 0xD8163841u) ^ sh;
    h ^= h >> 13u;
    h *= 0x5BD1E995u;
    h ^= h >> 15u;
    vec2 g = texelFetch(u_grad, ivec2(int((h >> 8u) & 255u), 0), 0).rg;
    return g.x * dx + g.y * dy;
}

float perlin(float x, float y, uint seed) {
    uint sh = seed * 0xCB1AB31Fu;
    float xf = floor(x);
    float yf = floor(y);
    int i = int(xf);
    int j = int(yf);
    float fx = x - xf;
    float fy = y - yf;
    float u = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    float v = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0);
    float n00 = pgrad(i, j, sh, fx, fy);
    float n10 = pgrad(i + 1, j, sh, fx - 1.0, fy);
    float n01 = pgrad(i, j + 1, sh, fx, fy - 1.0);
    float n11 = pgrad(i + 1, j + 1, sh, fx - 1.0, fy - 1.0);
    float a = n00 + (n10 - n00) * u;
    float b = n01 + (n11 - n01) * u;
    return (a + (b - a) * v) * 1.414;
}

float streak_at(float x, float y) {
    float s = 0.0;
    for (int k = 0; k < u_nstreak; k++) {
        s += u_streak[k].y * perlin(x * u_streak[k].x, y * u_streak[k].x, u_streak_seed[k]);
    }
    return s;
}

float tooth_noise_at(float x, float y) {
    float s = 0.0;
    for (int k = 0; k < u_ntoothn; k++) {
        s += u_toothn[k].y * perlin(x * u_toothn[k].x, y * u_toothn[k].x, u_toothn_seed[k]);
    }
    return s;
}

// The paper grain (pencil.rs Grain): 256 texels of 0.6 content px, wrapping.
float grain_bil(int level, float x, float y) {
    int side = 256 >> level;
    float texel = 0.6 * float(1 << level);
    float u = x / texel - 0.5;
    float v = y / texel - 0.5;
    float u0 = floor(u);
    float v0 = floor(v);
    float fu = u - u0;
    float fv = v - v0;
    int m = side - 1;
    int i = int(u0);
    int j = int(v0);
    float g00 = texelFetch(u_grain, ivec2(i & m, j & m), level).r;
    float g10 = texelFetch(u_grain, ivec2((i + 1) & m, j & m), level).r;
    float g01 = texelFetch(u_grain, ivec2(i & m, (j + 1) & m), level).r;
    float g11 = texelFetch(u_grain, ivec2((i + 1) & m, (j + 1) & m), level).r;
    float top = g00 * (1.0 - fu) + g10 * fu;
    float bottom = g01 * (1.0 - fu) + g11 * fu;
    return top * (1.0 - fv) + bottom * fv;
}

float grain_at(float x, float y) {
    int l0 = int(u_grain_lod.x);
    int l1 = int(u_grain_lod.y);
    float t = u_grain_lod.z;
    float a = grain_bil(l0, x, y);
    if (t <= 0.0 || l0 == l1) return a;
    return a + (grain_bil(l1, x, y) - a) * t;
}

int mirror(int i, int n) {
    float n2 = float(2 * n);
    int m = i - int(floor(float(i) / n2) * n2);
    return m < n ? m : 2 * n - 1 - m;
}

int wrap(int i, int n) {
    return i - int(floor(float(i) / float(n)) * float(n));
}

// The photo grains (pencil.rs PhotoGrain): mirrored along, rows repeating or mirrored.
float photo_bil(highp sampler2D tex, bool wrap_rows, int level, float s, float off) {
    ivec2 size = textureSize(tex, level);
    int w = size.x;
    int h = size.y;
    float scale = 1.0 / float(1 << level);
    float u = s * scale - 0.5;
    float r = off * scale + float(h) / 2.0 - 0.5;
    float u0 = floor(u);
    float r0 = floor(r);
    float fu = u - u0;
    float fr = r - r0;
    int iu = int(u0);
    int ir = int(r0);
    int c0 = mirror(iu, w);
    int c1 = mirror(iu + 1, w);
    int q0 = wrap_rows ? wrap(ir, h) : mirror(ir, h);
    int q1 = wrap_rows ? wrap(ir + 1, h) : mirror(ir + 1, h);
    float a = texelFetch(tex, ivec2(c0, q0), level).r;
    float b = texelFetch(tex, ivec2(c1, q0), level).r;
    float c = texelFetch(tex, ivec2(c0, q1), level).r;
    float d = texelFetch(tex, ivec2(c1, q1), level).r;
    float top = a + (b - a) * fu;
    float bottom = c + (d - c) * fu;
    return top + (bottom - top) * fr;
}

float photo_at(float s, float off) {
    vec4 l = u_photo_lod;
    if (l.w <= 0.0) return 0.0;
    float a = photo_bil(u_photo, true, int(l.x), s, off);
    float v = (int(l.x) == int(l.y) || l.z <= 0.0) ? a : a + (photo_bil(u_photo, true, int(l.y), s, off) - a) * l.z;
    return v * l.w;
}

float paper_at(float s, float off) {
    vec4 l = u_paper_lod;
    if (l.w <= 0.0) return 0.0;
    float a = photo_bil(u_paper, false, int(l.x), s, off);
    float v = (int(l.x) == int(l.y) || l.z <= 0.0) ? a : a + (photo_bil(u_paper, false, int(l.y), s, off) - a) * l.z;
    return v * l.w;
}

// The paper's height field (tooth.rs): 1024 texels of 0.15 content px, wrapping.
vec3 tooth_bil(int level, float x, float y) {
    int n = 1024 >> level;
    float scale = 1.0 / (0.15 * float(1 << level));
    float u = x * scale - 0.5;
    float w = y * scale - 0.5;
    float u0 = floor(u);
    float w0 = floor(w);
    float fu = u - u0;
    float fw = w - w0;
    int i = int(u0);
    int j = int(w0);
    int m = n - 1;
    vec3 a = texelFetch(u_tooth, ivec2(i & m, j & m), level).rgb;
    vec3 b = texelFetch(u_tooth, ivec2((i + 1) & m, j & m), level).rgb;
    vec3 c = texelFetch(u_tooth, ivec2(i & m, (j + 1) & m), level).rgb;
    vec3 d = texelFetch(u_tooth, ivec2((i + 1) & m, (j + 1) & m), level).rgb;
    vec3 top = a + (b - a) * fu;
    vec3 bottom = c + (d - c) * fu;
    return top + (bottom - top) * fw;
}

vec3 tooth_at(float x, float y) {
    int l0 = int(u_tooth_lod.x);
    int l1 = int(u_tooth_lod.y);
    float t = u_tooth_lod.z;
    vec3 a = tooth_bil(l0, x, y);
    if (l0 == l1 || t <= 0.0) return a;
    return a + (tooth_bil(l1, x, y) - a) * t;
}

vec2 along_at(float s) {
    float u = s / u_step;
    int k = min(int(max(u, 0.0)), u_nalong - 2);
    float f = u - float(k);
    vec2 a0 = texelFetch(u_along, ivec2(k % ROW, k / ROW), 0).rg;
    vec2 a1 = texelFetch(u_along, ivec2((k + 1) % ROW, (k + 1) / ROW), 0).rg;
    return a0 + (a1 - a0) * f;
}

float widen(float p) {
    float u = clamp(p, 0.0, 1.0) * 32.0;
    int k = min(int(u), 31);
    float f = u - float(k);
    return u_widths[k] + (u_widths[k + 1] - u_widths[k]) * f;
}

vec2 tilted(float fray, vec2 crisp, vec2 even, vec2 frayed) {
    if (fray < 0.5) return crisp + (even - crisp) * (fray * 2.0);
    return even + (frayed - even) * (fray * 2.0 - 1.0);
}

float pixel(float x, float y, float s, float off, float d, float half_, float p, float fray) {
    vec2 al = along_at(s);
    float wide = al.x;
    float ends = al.y;
    p = clamp(p, 0.0, 1.0);
    float h = max(half_, 0.3) * widen(p) * wide;
    float r = d / h;
    float fz = L_fleck_size / 0.6;
    if (L_fuzz > 0.0 && r > 0.5 && r < 1.6 + L_fuzz) {
        float fibre = grain_at(x / fz + 13.0, y / fz + 29.0);
        r -= L_fuzz * 2.0 * fray * clamp((fibre - 0.65) / 0.09, -2.0, 2.0) * 0.5 * sstep(0.5, 1.0, r);
    }
    vec2 e = tilted(fray, vec2(0.88, 0.98), vec2(L_core_from, L_core_to), vec2(0.32, 1.3));
    if (r >= max(e.y, 1.35)) return 0.0;
    float core = 1.0 - sstep(e.x, e.y, r);
    float press = core * ends * L_press * (L_dark_from + (L_dark_to - L_dark_from) * p);
    if (press <= 0.0) return 0.0;
    float streak = streak_at(s / L_streak_along, off / L_streak_across);
    float tooth = tooth_noise_at(x / L_tooth, y / L_tooth);
    float noise = L_streak_mix * streak + (1.0 - L_streak_mix) * tooth;
    float grain = L_grit * (0.35 + 0.65 * (1.0 - press)) * sstep(0.0, 0.25, press);
    float light = sstep(0.0, 0.2, press);
    float photo = -photo_at((s + u_seed) / L_photo_texel, off / L_photo_texel) / 186.0;
    photo = photo * L_photo * (1.0 + 1.5 * (1.0 - press)) * light;
    float bump = paper_at(x / L_paper_texel, y / L_paper_texel);
    float paper = L_paper * bump * (0.5 + 0.5 * (1.0 - press)) * light;
    float broad = 1.0 + L_uneven * perlin(x / L_uneven_size, y / L_uneven_size, 23u);
    float round_ = grain_at(x / fz, y / fz);
    float dragged = grain_at(s / (fz * 2.5) + 51.0, off / fz + 77.0);
    float fine = (0.5 * round_ + 0.5 * dragged - 0.65) / 0.09;
    float glints = L_glint * sstep(L_glint_from, L_glint_from + 0.9, fine);
    float flecks = L_fleck * (0.25 * fine - glints + 0.5 * sstep(0.9, 1.8, -fine)) * light;
    float a = (L_max * press + grain * noise + photo + paper + flecks) * broad;
    float k = L_knee;
    if (a > k && k < 1.0) a = k + (1.0 - k) * (1.0 - exp(-(a - k) / (1.0 - k)));
    return clamp(a, 0.0, 1.0);
}

// (laid, sheen, shadow)
vec3 deposit(float x, float y, float s, float off, float d, float half_, float p, float fray, vec2 dir) {
    vec2 al = along_at(s);
    float wide = al.x;
    float ends = al.y;
    p = clamp(p, 0.0, 1.0);
    float h = max(half_, 0.3) * widen(p) * wide;
    float r = d / h;
    vec2 e = tilted(fray, vec2(0.88, 1.02), vec2(L_core_from, 1.4), vec2(0.3, 1.75));
    if (r >= e.y) return vec3(0.0);
    float face_load = 1.0 - sstep(e.x, e.y, r);
    float ridges = 1.0 + 0.35 * streak_at(s / L_streak_along, off / L_streak_across);
    float load = face_load * ends * L_press * (L_load_from + (L_load_to - L_load_from) * p) * ridges;
    if (load <= 0.0) return vec3(0.0);
    vec3 t = tooth_at(x, y);
    float hgt = t.x;
    float gx = t.y;
    float gy = t.z;
    float spread = u_tooth_lod.w;
    float facing = -(gx * dir.x + gy * dir.y);
    float level = L_reach_top + (L_reach_bottom - L_reach_top) * min(load, 1.2);
    float soft = sqrt(L_reach_soft * L_reach_soft + max(1.0 - spread * spread, 0.0));
    float touched = sstep(level - soft, level + soft, hgt + L_face * 0.5 * facing * spread);
    float flakes = 1.0 - photo_at((s + u_seed) / L_photo_texel, off / L_photo_texel) / 186.0 * L_photo * 2.0;
    float broad = 1.0 + L_uneven * perlin(x / L_uneven_size, y / L_uneven_size, 23u);
    float laid = (L_deposit * load * touched * max(1.0 + L_face * 0.5 * clamp(facing, -1.0, 1.0), 0.0) + L_smear * load * sstep(0.55, 1.2, load)) * max(flakes, 0.0) * broad;
    float toward = clamp((gx + gy) * 0.70710678 * spread, 0.0, 2.0);
    float sheen = L_sheen * sstep(0.6, 1.1, load) * sstep(0.3, 1.6, hgt) * sstep(0.4, 1.4, toward);
    float away = clamp(-(gx + gy) * 0.70710678 * spread, 0.0, 1.0);
    float deep = sstep(-0.5, 1.2, -hgt) * spread;
    float shadow = L_shadow * face_load * ends * min(0.6 * away + 0.4 * deep, 1.0);
    return vec3(max(laid, 0.0), sheen, shadow);
}

vec4 seg(int k, int c) {
    return texelFetch(u_segs, ivec2((k % SEG_ROW) * 4 + c, k / SEG_ROW), 0);
}

void main() {
    ivec2 pix = ivec2(gl_FragCoord.xy);
    int i = pix.x;
    int j = pix.y;
    vec2 oc = texelFetch(u_tiles, pix / TILE, 0).rg;
    int first = int(oc.x);
    int count = int(oc.y);
    float x = u_origin.x + (float(i) + 0.5) * u_px;
    float y = u_origin.y + (float(j) + 0.5) * u_px;
    // The nearest point of each of two passes of the lead: squared distance, segment, how far
    // along it, the arc length there.
    float d2a = 3.0e38; int ka = -1; float ta = 0.0; float sa = 0.0;
    float d2b = 3.0e38; int kb = -1; float tb = 0.0; float sb = 0.0;
    for (int q = 0; q < count; q++) {
        int n = first + q;
        int k = int(texelFetch(u_list, ivec2(n % ROW, n / ROW), 0).r);
        vec4 box = seg(k, 3);
        if (float(i) < box.x || float(i) >= box.y || float(j) < box.z || float(j) >= box.w) continue;
        vec4 ad = seg(k, 0);
        vec4 lr = seg(k, 1);
        float py = y - ad.y;
        if (abs(ad.w) > 1e-6) {
            float c = ad.x + ad.z * py / ad.w;
            float wd = abs(lr.w * lr.x / ad.w);
            float lo = max(floor((c - wd - u_origin.x) / u_px), 0.0);
            float hi = max(floor((c + wd - u_origin.x) / u_px), 0.0) + 2.0;
            if (float(i) < lo || float(i) >= hi) continue;
        }
        float qx = x - ad.x;
        float t = clamp((qx * ad.z + py * ad.w) * lr.y, 0.0, 1.0);
        float ex = qx - ad.z * t;
        float ey = py - ad.w * t;
        float d2 = ex * ex + ey * ey;
        float s = lr.z + t * lr.x;
        if (ka < 0 || abs(s - sa) < u_gap) {
            if (d2 < d2a) { d2a = d2; ka = k; ta = t; sa = s; }
        } else if (kb < 0 || abs(s - sb) < u_gap) {
            if (d2 < d2b) { d2b = d2; kb = k; tb = t; sb = s; }
        } else if (d2 < max(d2a, d2b)) {
            if (d2a > d2b) { d2a = d2; ka = k; ta = t; sa = s; }
            else { d2b = d2; kb = k; tb = t; sb = s; }
        }
    }
    if (ka < 0) { o = vec4(0.0, 0.0, 0.0, 1.0); return; }
    float clear = 1.0;
    float both = 0.0;
    float laid = 0.0;
    float sheen = 0.0;
    float shadow = 0.0;
    float most = 0.0;
    float thickest = 0.0;
    bool physical = L_physical > 0.5;
    for (int pass = 0; pass < 2; pass++) {
        int k = pass == 0 ? ka : kb;
        if (k < 0) continue;
        float t = pass == 0 ? ta : tb;
        float d2 = pass == 0 ? d2a : d2b;
        float s = pass == 0 ? sa : sb;
        vec4 ad = seg(k, 0);
        vec4 lr = seg(k, 1);
        vec4 hp = seg(k, 2);
        float len = lr.x;
        float d = sqrt(d2);
        float off = len > 1e-6 ? (ad.z * (y - ad.y) - ad.w * (x - ad.x)) / len : d;
        float half_ = hp.x + (hp.y - hp.x) * t;
        float p = hp.z + (hp.w - hp.z) * t;
        float fray = 0.5;
        if (len > 1e-6) {
            float toward = (-ad.w * u_hand.x + ad.z * u_hand.y) / len;
            float side = off > 0.0 ? 1.0 : (off < 0.0 ? -1.0 : 1.0);
            fray = 0.5 + 0.5 * L_lean * clamp(side * toward, -1.0, 1.0);
        }
        if (physical) {
            vec2 dir = len > 1e-6 ? vec2(ad.z / len, ad.w / len) : vec2(1.0, 0.0);
            vec3 dep = deposit(x, y, s, off, d, half_, p, fray, dir);
            laid += dep.x;
            thickest = max(thickest, dep.x);
            sheen = max(sheen, dep.y);
            shadow = max(shadow, dep.z);
            if (L_blend >= 1.0) continue;
        }
        float a = pixel(x, y, s, off, d, half_, p, fray);
        most = max(most, a);
        both = clear < 1.0 ? (1.0 - clear) * a : 0.0;
        clear *= 1.0 - a;
    }
    float looks = 1.0 - clear + L_overlap * both;
    looks = most + L_cross * (looks - most);
    float a = looks;
    if (physical) {
        float w = clamp(L_blend, 0.0, 1.0);
        float one = 1.0 - exp(-thickest);
        float c = (one + L_cross * (1.0 - exp(-laid) - one)) * (1.0 - sheen);
        a = w * (c + (1.0 - c) * shadow) + (1.0 - w) * clamp(looks, 0.0, 1.0);
    }
    a = clamp(a, 0.0, 1.0);
    o = vec4(floor(a * 255.0 + 0.5) / 255.0, 0.0, 0.0, 1.0);
}
"#;

/// A running mean over 2·r + 1 pixels along [u_dir], the ends held (pencil.rs `box_blur`).
const BLUR: &str = r#"
uniform highp sampler2D u_src;
uniform int u_r;
uniform ivec2 u_dir;
uniform ivec2 u_size;
out vec4 o;
void main() {
    ivec2 p = ivec2(gl_FragCoord.xy);
    float sum = 0.0;
    for (int k = -u_r; k <= u_r; k++) {
        sum += texelFetch(u_src, clamp(p + u_dir * k, ivec2(0), u_size - 1), 0).r;
    }
    o = vec4(sum / float(2 * u_r + 1), 0.0, 0.0, 1.0);
}
"#;

/// The relief from the blurred coverage, then the colour (pencil.rs `relief` and `pencil_rgba`).
const FINISH: &str = r#"
uniform highp sampler2D u_cov;
uniform highp sampler2D u_z;
uniform int u_relief;
uniform float u_k;
uniform ivec2 u_size;
uniform vec3 u_rgb;
uniform float u_opacity;
out vec4 o;
float z(ivec2 p) { return texelFetch(u_z, p, 0).r; }
float round_away(float x) { return sign(x) * floor(abs(x) + 0.5); }
void main() {
    ivec2 p = ivec2(gl_FragCoord.xy);
    int w = u_size.x;
    int h = u_size.y;
    float v = 0.0;
    if (u_relief == 1 && p.x >= 1 && p.x < w - 1 && p.y >= 1 && p.y < h - 1) {
        float gx = (z(p + ivec2(1, 0)) - z(p - ivec2(1, 0))) * u_k;
        float gy = (z(p + ivec2(0, 1)) - z(p - ivec2(0, 1))) * u_k;
        float lit = -(gx + gy) * 0.70710678;
        float edge = min(float(min(min(p.x, w - 1 - p.x), min(p.y, h - 1 - p.y))) / 3.0, 1.0) * RELIEF;
        float q = round_away(max(min(lit, edge), -edge) / RELIEF * 127.0);
        v = q / 127.0 * RELIEF;
    }
    float a = texelFetch(u_cov, p, 0).r * u_opacity;
    float sr = v >= 0.0 ? v : 0.0;
    float sa = v >= 0.0 ? v : -v;
    vec3 rgb = floor((u_rgb * a + sr * (1.0 - a)) * 255.0 + 0.5) / 255.0;
    o = vec4(rgb, floor((a + sa * (1.0 - a)) * 255.0 + 0.5) / 255.0);
}
"#;

/// The card's side of pencil drawing: its programs and the grains, uploaded once.
pub struct GpuPencil {
    gl: Arc<glow::Context>,
    coverage: glow::Program,
    blur: glow::Program,
    finish: glow::Program,
    vao: glow::VertexArray,
    grad: glow::Texture,
    grain: glow::Texture,
    photo: glow::Texture,
    paper: glow::Texture,
    /// The paper's height field: only uploaded once a stroke in the deposit model needs it.
    tooth: Option<glow::Texture>,
    /// A 1 × 1 texture bound where nothing else is.
    empty: glow::Texture,
    fbo: glow::Framebuffer,
}

/// Saved GL state, put back when drawing is done so egui's painter finds what it left.
struct Saved {
    fbo: Option<glow::Framebuffer>,
    program: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    active: i32,
    tex0: Option<glow::Texture>,
    viewport: [i32; 4],
    scissor: bool,
    blend: bool,
    depth: bool,
    cull: bool,
    srgb: bool,
}

fn gl_err(gl: &glow::Context, what: &str) -> Result<(), String> {
    let e = unsafe { gl.get_error() };
    if e == glow::NO_ERROR { Ok(()) } else { Err(format!("GL error 0x{e:x} at {what}")) }
}

impl GpuPencil {
    /// Compiles the programs and uploads the grains. Err (never a panic) when the card cannot.
    pub fn new(gl: Arc<glow::Context>) -> Result<GpuPencil, String> {
        // For testing the fallback: act as a card that cannot.
        if std::env::var_os("ONECOAT_GPU_BREAK").is_some() {
            return Err("ONECOAT_GPU_BREAK is set".into());
        }
        let version = eframe::egui_glow::ShaderVersion::get(&gl);
        if !version.is_new_shader_interface() {
            return Err(format!("OpenGL too old for the pencil shader ({version:?})"));
        }
        let es = matches!(version, eframe::egui_glow::ShaderVersion::Es300);
        // GLSL 1.40 has no layout or uint suffix issues; 3.30 is safer for texelFetch with ints.
        let head = if es { "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n".to_string() } else { "#version 330 core\n".to_string() };
        let looks = look_values(&Look::default());
        let mut defs = format!("#define NLOOK {}\n#define ROW {ROW}\n#define SEG_ROW {SEG_ROW}\n#define TILE {TILE}\n#define RELIEF {:.8}\n", looks.len(), crate::pencil::RELIEF);
        for (k, (name, _)) in looks.iter().enumerate() {
            defs += &format!("#define L_{name} u_l[{k}]\n");
        }
        unsafe {
            while gl.get_error() != glow::NO_ERROR {}
            let link = |frag: &str| -> Result<glow::Program, String> {
                let program = gl.create_program()?;
                let mut shaders = Vec::new();
                for (kind, src) in [(glow::VERTEX_SHADER, format!("{head}{VERTEX}")), (glow::FRAGMENT_SHADER, format!("{head}{defs}{frag}"))] {
                    let sh = gl.create_shader(kind)?;
                    gl.shader_source(sh, &src);
                    gl.compile_shader(sh);
                    if !gl.get_shader_compile_status(sh) {
                        let log = gl.get_shader_info_log(sh);
                        gl.delete_shader(sh);
                        gl.delete_program(program);
                        return Err(format!("pencil shader: {log}"));
                    }
                    gl.attach_shader(program, sh);
                    shaders.push(sh);
                }
                gl.link_program(program);
                for sh in shaders {
                    gl.detach_shader(program, sh);
                    gl.delete_shader(sh);
                }
                if !gl.get_program_link_status(program) {
                    let log = gl.get_program_info_log(program);
                    gl.delete_program(program);
                    return Err(format!("pencil program: {log}"));
                }
                Ok(program)
            };
            let coverage = link(COVERAGE)?;
            let blur = link(BLUR)?;
            let finish = link(FINISH)?;
            let vao = gl.create_vertex_array()?;
            let g = crate::pencil::gradients();
            let grad = float_texture(&gl, glow::RG32F, glow::RG, 256, 1, &g.iter().flat_map(|v| *v).collect::<Vec<f32>>())?;
            let grain = mip_texture(&gl, &crate::pencil::Grain::shared().levels.iter().enumerate().map(|(k, l)| (256 >> k, 256 >> k, l.as_slice())).collect::<Vec<_>>())?;
            let photo = mip_texture(&gl, &crate::pencil::PhotoGrain::shared().levels.iter().map(|(w, h, v)| (*w, *h, v.as_slice())).collect::<Vec<_>>())?;
            let paper = mip_texture(&gl, &crate::pencil::PhotoGrain::paper().levels.iter().map(|(w, h, v)| (*w, *h, v.as_slice())).collect::<Vec<_>>())?;
            let empty = float_texture(&gl, glow::RGBA32F, glow::RGBA, 1, 1, &[0.0; 4])?;
            let fbo = gl.create_framebuffer()?;
            gl_err(&gl, "setting up the pencil shader")?;
            Ok(GpuPencil { gl, coverage, blur, finish, vao, grad, grain, photo, paper, tooth: None, empty, fbo })
        }
    }

    fn save(&self) -> Saved {
        let gl = &self.gl;
        unsafe {
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            let active = gl.get_parameter_i32(glow::ACTIVE_TEXTURE);
            gl.active_texture(glow::TEXTURE0);
            Saved {
                fbo: gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING),
                program: gl.get_parameter_program(glow::CURRENT_PROGRAM),
                vao: gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING),
                active,
                tex0: gl.get_parameter_texture(glow::TEXTURE_BINDING_2D),
                viewport,
                scissor: gl.is_enabled(glow::SCISSOR_TEST),
                blend: gl.is_enabled(glow::BLEND),
                depth: gl.is_enabled(glow::DEPTH_TEST),
                cull: gl.is_enabled(glow::CULL_FACE),
                srgb: !cfg!(target_os = "android") && gl.is_enabled(glow::FRAMEBUFFER_SRGB),
            }
        }
    }

    fn restore(&self, s: Saved) {
        let gl = &self.gl;
        unsafe {
            let set = |cap: u32, on: bool| if on { gl.enable(cap) } else { gl.disable(cap) };
            gl.bind_framebuffer(glow::FRAMEBUFFER, s.fbo);
            gl.use_program(s.program);
            gl.bind_vertex_array(s.vao);
            for unit in 0..10 {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, None);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, s.tex0);
            gl.active_texture(s.active as u32);
            gl.viewport(s.viewport[0], s.viewport[1], s.viewport[2], s.viewport[3]);
            set(glow::SCISSOR_TEST, s.scissor);
            set(glow::BLEND, s.blend);
            set(glow::DEPTH_TEST, s.depth);
            set(glow::CULL_FACE, s.cull);
            if !cfg!(target_os = "android") {
                set(glow::FRAMEBUFFER_SRGB, s.srgb);
            }
            while gl.get_error() != glow::NO_ERROR {}
        }
    }

    /// The stroke [plan] drawn on the card in colour [rgb] at [opacity]: the same premultiplied
    /// RGBA image as `pencil_rgba(&plan.raster(), rgb, opacity)`, row by row from the top.
    pub fn draw(&mut self, plan: &Plan, rgb: [u8; 3], opacity: f32) -> Result<Vec<[u8; 4]>, String> {
        let saved = self.save();
        let out = self.draw_inner(plan, rgb, opacity, false).map(|(rgba, _)| rgba);
        self.restore(saved);
        out
    }

    /// The coverage alone (for comparing with the processor's).
    pub fn coverage(&mut self, plan: &Plan) -> Result<Vec<u8>, String> {
        let saved = self.save();
        let out = self.draw_inner(plan, [0, 0, 0], 1.0, true).map(|(_, a)| a);
        self.restore(saved);
        out
    }

    fn draw_inner(&mut self, plan: &Plan, rgb: [u8; 3], opacity: f32, coverage_only: bool) -> Result<(Vec<[u8; 4]>, Vec<u8>), String> {
        let gl = self.gl.clone();
        let gl = &*gl;
        let (w, h) = (plan.width, plan.height);
        let max = unsafe { gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) }.max(0) as usize;
        if w == 0 || h == 0 || w > max || h > max {
            return Err(format!("{w}×{h} is too large for the card"));
        }
        let shade = &plan.shade;
        let look = &shade.look;
        if look.physical && self.tooth.is_none() {
            let t = crate::tooth::Tooth::shared();
            let levels: Vec<(usize, usize, Vec<f32>)> = t.levels.iter().map(|(n, v)| (*n, *n, v.iter().flat_map(|c| [c[0], c[1], c[2], 0.0]).collect())).collect();
            self.tooth = Some(unsafe { mip_texture_rgba(gl, &levels)? });
        }
        unsafe {
            while gl.get_error() != glow::NO_ERROR {}
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            if !cfg!(target_os = "android") {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            gl.bind_vertex_array(Some(self.vao));
        }
        // The segments, 4 texels each: (a, d), (len, 1/len², arc, reach), (half, pressure), box.
        let mut segs = vec![0.0f32; SEG_ROW * 16 * plan.segs.len().div_ceil(SEG_ROW).max(1)];
        for (k, sg) in plan.segs.iter().enumerate() {
            let at = k * 16;
            segs[at..at + 16].copy_from_slice(&[
                sg.a[0], sg.a[1], sg.d[0], sg.d[1], sg.len, sg.inv_len2, sg.arc, sg.reach, sg.half[0], sg.half[1], sg.pressure[0], sg.pressure[1], sg.i[0] as f32, sg.i[1] as f32, sg.j[0] as f32, sg.j[1] as f32,
            ]);
        }
        // Per tile, the segments whose box reaches into it, in order.
        let (tw, th) = (w.div_ceil(TILE), h.div_ceil(TILE));
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); tw * th];
        for (k, sg) in plan.segs.iter().enumerate() {
            if sg.i[0] >= sg.i[1] || sg.j[0] >= sg.j[1] {
                continue;
            }
            for ty in sg.j[0] / TILE..=((sg.j[1] - 1) / TILE).min(th - 1) {
                for tx in sg.i[0] / TILE..=((sg.i[1] - 1) / TILE).min(tw - 1) {
                    lists[ty * tw + tx].push(k as u32);
                }
            }
        }
        let mut tiles = vec![0.0f32; tw * th * 2];
        let mut list = Vec::new();
        for (t, l) in lists.iter().enumerate() {
            tiles[2 * t] = list.len() as f32;
            tiles[2 * t + 1] = l.len() as f32;
            list.extend(l.iter().map(|&k| k as f32));
        }
        if list.len() >= 1 << 24 {
            return Err("too many segments for the card".into());
        }
        list.resize(ROW * list.len().div_ceil(ROW).max(1), 0.0);
        let mut along: Vec<f32> = shade.along.iter().flat_map(|a| *a).collect();
        along.resize(2 * ROW * shade.along.len().div_ceil(ROW).max(1), 0.0);
        let mut temp = Vec::new();
        let result = (|| -> Result<(Vec<[u8; 4]>, Vec<u8>), String> {
            let t_segs = unsafe { float_texture(gl, glow::RGBA32F, glow::RGBA, SEG_ROW * 4, segs.len() / (SEG_ROW * 16), &segs)? };
            temp.push(t_segs);
            let t_tiles = unsafe { float_texture(gl, glow::RG32F, glow::RG, tw, th, &tiles)? };
            temp.push(t_tiles);
            let t_list = unsafe { float_texture(gl, glow::R32F, glow::RED, ROW, list.len() / ROW, &list)? };
            temp.push(t_list);
            let t_along = unsafe { float_texture(gl, glow::RG32F, glow::RG, ROW, along.len() / (2 * ROW), &along)? };
            temp.push(t_along);
            let cov = unsafe { target(gl, glow::R8, glow::RED, glow::UNSIGNED_BYTE, w, h)? };
            temp.push(cov);
            unsafe {
                let p = self.coverage;
                gl.use_program(Some(p));
                let loc = |n: &str| gl.get_uniform_location(p, n);
                let bind = |unit: u32, name: &str, tex: glow::Texture| {
                    gl.active_texture(glow::TEXTURE0 + unit);
                    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                    gl.uniform_1_i32(loc(name).as_ref(), unit as i32);
                };
                bind(0, "u_segs", t_segs);
                bind(1, "u_tiles", t_tiles);
                bind(2, "u_list", t_list);
                bind(3, "u_along", t_along);
                bind(4, "u_grad", self.grad);
                bind(5, "u_grain", self.grain);
                bind(6, "u_photo", self.photo);
                bind(7, "u_paper", self.paper);
                bind(8, "u_tooth", self.tooth.unwrap_or(self.empty));
                let values: Vec<f32> = look_values(look).iter().map(|v| v.1).collect();
                gl.uniform_1_f32_slice(loc("u_l").as_ref(), &values);
                gl.uniform_2_f32(loc("u_origin").as_ref(), plan.x0, plan.y0);
                gl.uniform_1_f32(loc("u_px").as_ref(), plan.px);
                gl.uniform_1_f32(loc("u_gap").as_ref(), plan.gap);
                gl.uniform_2_f32(loc("u_hand").as_ref(), shade.hand[0], shade.hand[1]);
                gl.uniform_1_f32_slice(loc("u_widths").as_ref(), &shade.widths);
                gl.uniform_1_f32(loc("u_seed").as_ref(), shade.seed);
                gl.uniform_1_f32(loc("u_step").as_ref(), shade.step);
                gl.uniform_1_i32(loc("u_nalong").as_ref(), shade.along.len() as i32);
                for (name, oct) in [("u_streak", &shade.streak), ("u_toothn", &shade.tooth)] {
                    let kept = &oct.kept[..oct.kept.len().min(OCTAVES)];
                    let mut fw = [0.0f32; 2 * OCTAVES];
                    let mut seeds = [0u32; OCTAVES];
                    for (k, &(f, wgt, seed)) in kept.iter().enumerate() {
                        fw[2 * k] = f;
                        fw[2 * k + 1] = wgt;
                        seeds[k] = seed;
                    }
                    gl.uniform_2_f32_slice(loc(name).as_ref(), &fw);
                    gl.uniform_1_u32_slice(loc(&format!("{name}_seed")).as_ref(), &seeds);
                    gl.uniform_1_i32(loc(if name == "u_streak" { "u_nstreak" } else { "u_ntoothn" }).as_ref(), kept.len() as i32);
                }
                let lod = |l: &crate::pencil::Lod| [l.l0 as f32, l.l1 as f32, l.t, l.keep];
                gl.uniform_4_f32_slice(loc("u_photo_lod").as_ref(), &lod(&shade.photo.1));
                gl.uniform_4_f32_slice(loc("u_paper_lod").as_ref(), &lod(&shade.paper.1));
                gl.uniform_4_f32_slice(loc("u_grain_lod").as_ref(), &lod(&shade.grain.1));
                let tl = shade.height.as_ref().map_or([0.0, 0.0, 0.0, 1.0], |(_, l)| [l.l0 as f32, l.l1 as f32, l.t, l.spread]);
                gl.uniform_4_f32_slice(loc("u_tooth_lod").as_ref(), &tl);
                gl_err(gl, "pencil uniforms")?;
                self.fill(gl, cov, w, h)?;
            }
            let alpha = if coverage_only { unsafe { read(gl, self.fbo, cov, w, h, glow::RED)? } } else { Vec::new() };
            if coverage_only {
                return Ok((Vec::new(), alpha));
            }
            // The pressed paper: the coverage blurred twice each way, as on the processor.
            let relief = look.dent > 0.0 && w >= 3 && h >= 3;
            let mut z = cov;
            if relief {
                let r = ((plan.hmax * look.dent_spread / plan.px).round() as usize).clamp(1, 64) as i32;
                let a = unsafe { target(gl, glow::R32F, glow::RED, glow::FLOAT, w, h)? };
                temp.push(a);
                let b = unsafe { target(gl, glow::R32F, glow::RED, glow::FLOAT, w, h)? };
                temp.push(b);
                let mut src = cov;
                for (k, dir) in [[1, 0], [0, 1], [1, 0], [0, 1]].into_iter().enumerate() {
                    let dst = if k % 2 == 0 { a } else { b };
                    unsafe {
                        gl.use_program(Some(self.blur));
                        let loc = |n: &str| gl.get_uniform_location(self.blur, n);
                        gl.active_texture(glow::TEXTURE0);
                        gl.bind_texture(glow::TEXTURE_2D, Some(src));
                        gl.uniform_1_i32(loc("u_src").as_ref(), 0);
                        gl.uniform_1_i32(loc("u_r").as_ref(), r);
                        gl.uniform_2_i32(loc("u_dir").as_ref(), dir[0], dir[1]);
                        gl.uniform_2_i32(loc("u_size").as_ref(), w as i32, h as i32);
                        self.fill(gl, dst, w, h)?;
                    }
                    src = dst;
                }
                z = src;
            }
            let out = unsafe { target(gl, glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE, w, h)? };
            temp.push(out);
            unsafe {
                gl.use_program(Some(self.finish));
                let loc = |n: &str| gl.get_uniform_location(self.finish, n);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(cov));
                gl.uniform_1_i32(loc("u_cov").as_ref(), 0);
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(z));
                gl.uniform_1_i32(loc("u_z").as_ref(), 1);
                gl.uniform_1_i32(loc("u_relief").as_ref(), relief as i32);
                gl.uniform_1_f32(loc("u_k").as_ref(), look.dent / (2.0 * plan.px));
                gl.uniform_2_i32(loc("u_size").as_ref(), w as i32, h as i32);
                gl.uniform_3_f32(loc("u_rgb").as_ref(), rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0);
                gl.uniform_1_f32(loc("u_opacity").as_ref(), opacity);
                self.fill(gl, out, w, h)?;
                let bytes = read(gl, self.fbo, out, w, h, glow::RGBA)?;
                Ok((bytes.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(), Vec::new()))
            }
        })();
        unsafe {
            for t in temp {
                gl.delete_texture(t);
            }
        }
        result
    }

    /// Draws the bound program over all of [dst] (w × h), a block at a time.
    unsafe fn fill(&self, gl: &glow::Context, dst: glow::Texture, w: usize, h: usize) -> Result<(), String> {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(dst), 0);
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("the card cannot draw into this image (0x{status:x})"));
            }
            gl.viewport(0, 0, w as i32, h as i32);
            gl.enable(glow::SCISSOR_TEST);
            let (w, h) = (w as i32, h as i32);
            let mut y = 0;
            while y < h {
                let mut x = 0;
                while x < w {
                    gl.scissor(x, y, BLOCK.min(w - x), BLOCK.min(h - y));
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    // Hand each block to the card on its own, so none runs long.
                    gl.flush();
                    x += BLOCK;
                }
                y += BLOCK;
            }
            gl.disable(glow::SCISSOR_TEST);
            gl_err(gl, "drawing pencil")
        }
    }

    /// Frees what was uploaded. Call with the context current (in `on_exit`).
    pub fn destroy(self) {
        let gl = &self.gl;
        unsafe {
            for p in [self.coverage, self.blur, self.finish] {
                gl.delete_program(p);
            }
            gl.delete_vertex_array(self.vao);
            for t in [self.grad, self.grain, self.photo, self.paper, self.empty].into_iter().chain(self.tooth) {
                gl.delete_texture(t);
            }
            gl.delete_framebuffer(self.fbo);
        }
    }
}

fn params(gl: &glow::Context, mips: i32) {
    unsafe {
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, if mips > 0 { glow::NEAREST_MIPMAP_NEAREST } else { glow::NEAREST } as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, mips);
    }
}

fn bytes(v: &[f32]) -> &[u8] {
    // SAFETY: f32 has no padding and any byte pattern is a valid u8.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

unsafe fn float_texture(gl: &glow::Context, internal: u32, format: u32, w: usize, h: usize, data: &[f32]) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        params(gl, 0);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.tex_image_2d(glow::TEXTURE_2D, 0, internal as i32, w as i32, h as i32, 0, format, glow::FLOAT, glow::PixelUnpackData::Slice(Some(bytes(data))));
        if let Err(e) = gl_err(gl, "uploading pencil data") {
            gl.delete_texture(t);
            return Err(e);
        }
        Ok(t)
    }
}

/// A one-channel float texture with the given mip levels (sides as given, as GL halves them).
unsafe fn mip_texture(gl: &glow::Context, levels: &[(usize, usize, &[f32])]) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        params(gl, levels.len() as i32 - 1);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        for (k, (w, h, v)) in levels.iter().enumerate() {
            gl.tex_image_2d(glow::TEXTURE_2D, k as i32, glow::R32F as i32, *w as i32, *h as i32, 0, glow::RED, glow::FLOAT, glow::PixelUnpackData::Slice(Some(bytes(v))));
        }
        if let Err(e) = gl_err(gl, "uploading the pencil grain") {
            gl.delete_texture(t);
            return Err(e);
        }
        Ok(t)
    }
}

unsafe fn mip_texture_rgba(gl: &glow::Context, levels: &[(usize, usize, Vec<f32>)]) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        params(gl, levels.len() as i32 - 1);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        for (k, (w, h, v)) in levels.iter().enumerate() {
            gl.tex_image_2d(glow::TEXTURE_2D, k as i32, glow::RGBA32F as i32, *w as i32, *h as i32, 0, glow::RGBA, glow::FLOAT, glow::PixelUnpackData::Slice(Some(bytes(v))));
        }
        if let Err(e) = gl_err(gl, "uploading the paper's height") {
            gl.delete_texture(t);
            return Err(e);
        }
        Ok(t)
    }
}

/// An empty image to draw into.
unsafe fn target(gl: &glow::Context, internal: u32, format: u32, ty: u32, w: usize, h: usize) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        params(gl, 0);
        gl.tex_image_2d(glow::TEXTURE_2D, 0, internal as i32, w as i32, h as i32, 0, format, ty, glow::PixelUnpackData::Slice(None));
        if let Err(e) = gl_err(gl, "making a pencil image") {
            gl.delete_texture(t);
            return Err(e);
        }
        Ok(t)
    }
}

/// [tex]'s pixels (one byte per channel of [format]), bottom row of GL first, which is the
/// image's top row.
unsafe fn read(gl: &glow::Context, fbo: glow::Framebuffer, tex: glow::Texture, w: usize, h: usize, format: u32) -> Result<Vec<u8>, String> {
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        let channels = if format == glow::RGBA { 4 } else { 1 };
        let mut out = vec![0u8; w * h * channels];
        if channels == 1 {
            // Reading one channel is not allowed everywhere (ES): read RGBA and keep red.
            let mut rgba = vec![0u8; w * h * 4];
            gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut rgba)));
            for (o, c) in out.iter_mut().zip(rgba.chunks_exact(4)) {
                *o = c[0];
            }
        } else {
            gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut out)));
        }
        gl_err(gl, "reading the pencil image back")?;
        Ok(out)
    }
}

/// The app's side: whether the card draws strokes, set up the first time it is asked to, and given
/// up for the session (falling back to the processor) at the first thing that goes wrong.
#[derive(Default)]
pub struct GpuStrokes {
    gl: Option<Arc<glow::Context>>,
    ready: Option<GpuPencil>,
    /// Why the card is not used, once it failed.
    failed: Option<String>,
}

impl GpuStrokes {
    /// The window's GL context (from `eframe::Frame::gl`, each frame).
    pub fn set_gl(&mut self, gl: Option<&Arc<glow::Context>>) {
        if self.gl.is_none() {
            self.gl = gl.cloned();
        }
    }

    /// Whether strokes should be handed to the card, given the setting [wanted].
    pub fn usable(&self, wanted: bool) -> bool {
        wanted && self.gl.is_some() && self.failed.is_none()
    }

    /// Why the card is not drawing strokes, if it failed.
    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// [plan] drawn on the card (see [GpuPencil::draw]); None when the card cannot, from then on.
    pub fn draw(&mut self, plan: &Plan, rgb: [u8; 3], opacity: f32) -> Option<Vec<[u8; 4]>> {
        if self.failed.is_some() {
            return None;
        }
        let gl = self.gl.clone()?;
        let ready = &mut self.ready;
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if ready.is_none() {
                let name = unsafe { gl.get_parameter_string(glow::RENDERER) };
                *ready = Some(GpuPencil::new(gl)?);
                eprintln!("OneCoat: pencil strokes are drawn on the graphics card ({name})");
            }
            ready.as_mut().expect("set up").draw(plan, rgb, opacity)
        }));
        match out {
            Ok(Ok(rgba)) => Some(rgba),
            Ok(Err(e)) => {
                self.give_up(e);
                None
            }
            Err(_) => {
                self.give_up("the pencil shader panicked".into());
                None
            }
        }
    }

    fn give_up(&mut self, why: String) {
        eprintln!("OneCoat: strokes are drawn on the processor: {why}");
        if let Some(g) = self.ready.take() {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.destroy()));
        }
        self.failed = Some(why);
    }

    /// Frees the card's resources (on exit, with the context current).
    pub fn destroy(&mut self) {
        if let Some(g) = self.ready.take() {
            g.destroy();
        }
    }
}

/// How much of the darkening where two pencil strokes overlap is kept, against plain layering
/// (1). The owner (Dec 5) asked for 30 % less; calibrated by the test of that name so the overlap
/// darkens 70 % as much as before, seen against a single line.
pub const BETWEEN: f32 = 0.3;

/// The pencil strokes of a run, laid over each other, as the card composites them: the plain
/// layering ([over], premultiplied) and the darkest of them per channel ([max]) mixed, keeping
/// [BETWEEN] of what layering adds over the darkest alone.
pub fn layered(layers: &[[f32; 4]], keep: f32) -> [f32; 4] {
    let (mut over, mut max) = ([0.0f32; 4], [0.0f32; 4]);
    for l in layers {
        for c in 0..4 {
            over[c] = l[c] + over[c] * (1.0 - l[3]);
            max[c] = max[c].max(l[c]);
        }
    }
    std::array::from_fn(|c| max[c] + keep * (over[c] - max[c]))
}

const QUAD_VERTEX: &str = r#"
uniform vec4 u_rect; // x0, y0 (top), x1, y1 (bottom) in clip space
out vec2 v_uv;
void main() {
    vec2 c = vec2(float(gl_VertexID & 1), float((gl_VertexID >> 1) & 1));
    v_uv = c;
    gl_Position = vec4(mix(u_rect.x, u_rect.z, c.x), mix(u_rect.y, u_rect.w, c.y), 0.0, 1.0);
}
"#;

const QUAD_FRAGMENT: &str = r#"
uniform sampler2D u_tex;
in vec2 v_uv;
out vec4 o;
void main() { o = texture(u_tex, v_uv); }
"#;

/// [layered] per pixel: the plain layering and the darkest, mixed.
const MIX_FRAGMENT: &str = r#"
uniform highp sampler2D u_over;
uniform highp sampler2D u_max;
uniform ivec2 u_origin;
uniform float u_keep;
out vec4 o;
void main() {
    ivec2 p = ivec2(gl_FragCoord.xy) - u_origin;
    vec4 over = texelFetch(u_over, p, 0);
    vec4 m = texelFetch(u_max, p, 0);
    o = m + u_keep * (over - m);
}
"#;

/// What the compositor keeps on the card between frames.
struct LayerGl {
    quad: glow::Program,
    mix: glow::Program,
    vao: glow::VertexArray,
    fbo: glow::Framebuffer,
    /// The plain layering and the darkest, at [size].
    over: glow::Texture,
    max: glow::Texture,
    size: [i32; 2],
}

/// Pencil strokes that overlap, composited together on the card so their overlap darkens
/// [BETWEEN] as much as plain layering would add (see [layered]). Used only with "Use GPU for
/// strokes" on; anything that goes wrong turns it off for the session (the strokes are then
/// laid over each other plainly, as before).
#[derive(Clone, Default)]
pub struct Layers {
    gl: Arc<std::sync::Mutex<Option<LayerGl>>>,
    failed: Arc<std::sync::Mutex<Option<String>>>,
}

impl Layers {
    /// Why compositing was given up, if it was.
    pub fn failed(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|f| f.clone())
    }

    /// A shape that draws the textures [run] (texture, rectangle in points, in order) composited,
    /// clipped to [clip]. [ctx] is asked to repaint if it fails, so the plain way takes over.
    pub fn shape(&self, clip: egui::Rect, run: Vec<(egui::TextureId, egui::Rect)>, ctx: &egui::Context) -> egui::Shape {
        let me = self.clone();
        let ctx = ctx.clone();
        let cb = eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.draw(&info, painter, &run)));
            let why = match out {
                Ok(Ok(())) => return,
                Ok(Err(e)) => e,
                Err(_) => "the compositor panicked".into(),
            };
            eprintln!("OneCoat: overlapping pencil strokes are layered plainly: {why}");
            if let Ok(mut f) = me.failed.lock() {
                *f = Some(why);
            }
            ctx.request_repaint();
        });
        egui::Shape::Callback(egui::PaintCallback { rect: clip, callback: Arc::new(cb) })
    }

    fn draw(&self, info: &egui::PaintCallbackInfo, painter: &eframe::egui_glow::Painter, run: &[(egui::TextureId, egui::Rect)]) -> Result<(), String> {
        if self.failed().is_some() {
            return Ok(());
        }
        let gl = painter.gl();
        let vp = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let (w, h) = (vp.width_px.max(1), vp.height_px.max(1));
        let mut guard = self.gl.lock().map_err(|_| "lock".to_string())?;
        if guard.is_none() {
            if std::env::var_os("ONECOAT_GPU_BREAK").is_some() {
                return Err("ONECOAT_GPU_BREAK is set".into());
            }
            *guard = Some(unsafe { LayerGl::new(gl)? });
        }
        let lg = guard.as_mut().expect("set up");
        unsafe {
            while gl.get_error() != glow::NO_ERROR {}
            let vao = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
            if lg.size != [w, h] {
                for t in [lg.over, lg.max] {
                    gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                }
                lg.size = [w, h];
                gl_err(gl, "sizing the pencil layers")?;
            }
            gl.bind_vertex_array(Some(lg.vao));
            gl.disable(glow::SCISSOR_TEST);
            gl.use_program(Some(lg.quad));
            gl.active_texture(glow::TEXTURE0);
            gl.uniform_1_i32(gl.get_uniform_location(lg.quad, "u_tex").as_ref(), 0);
            let rect_loc = gl.get_uniform_location(lg.quad, "u_rect");
            let v = info.viewport;
            let ndc = |p: egui::Pos2| [(p.x - v.min.x) / v.width() * 2.0 - 1.0, 1.0 - (p.y - v.min.y) / v.height() * 2.0];
            gl.enable(glow::BLEND);
            for (target, eq) in [(lg.over, glow::FUNC_ADD), (lg.max, glow::MAX)] {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(lg.fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(target), 0);
                if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                    gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
                    return Err("the card cannot draw the pencil layers".into());
                }
                gl.viewport(0, 0, w, h);
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.blend_equation(eq);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                for (id, r) in run {
                    let Some(tex) = painter.texture(*id) else { continue };
                    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                    let (a, b) = (ndc(r.min), ndc(r.max));
                    gl.uniform_4_f32(rect_loc.as_ref(), a[0], a[1], b[0], b[1]);
                    gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                }
            }
            // Onto the window, over what is there, within the page's clip.
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            gl.viewport(vp.left_px, vp.from_bottom_px, w, h);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
            gl.use_program(Some(lg.mix));
            let loc = |n: &str| gl.get_uniform_location(lg.mix, n);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(lg.over));
            gl.uniform_1_i32(loc("u_over").as_ref(), 0);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(lg.max));
            gl.uniform_1_i32(loc("u_max").as_ref(), 1);
            gl.uniform_2_i32(loc("u_origin").as_ref(), vp.left_px, vp.from_bottom_px);
            gl.uniform_1_f32(loc("u_keep").as_ref(), BETWEEN);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(vao);
            gl_err(gl, "compositing pencil")
        }
    }
}

impl LayerGl {
    unsafe fn new(gl: &glow::Context) -> Result<LayerGl, String> {
        let version = eframe::egui_glow::ShaderVersion::get(gl);
        if !version.is_new_shader_interface() {
            return Err(format!("OpenGL too old for the pencil compositor ({version:?})"));
        }
        let es = matches!(version, eframe::egui_glow::ShaderVersion::Es300);
        let head = if es { "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n" } else { "#version 330 core\n" };
        unsafe {
            let link = |vs: &str, fs: &str| -> Result<glow::Program, String> {
                let program = gl.create_program()?;
                let mut shaders = Vec::new();
                for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                    let sh = gl.create_shader(kind)?;
                    gl.shader_source(sh, &format!("{head}{src}"));
                    gl.compile_shader(sh);
                    if !gl.get_shader_compile_status(sh) {
                        let log = gl.get_shader_info_log(sh);
                        gl.delete_shader(sh);
                        gl.delete_program(program);
                        return Err(format!("compositor shader: {log}"));
                    }
                    gl.attach_shader(program, sh);
                    shaders.push(sh);
                }
                gl.link_program(program);
                for sh in shaders {
                    gl.detach_shader(program, sh);
                    gl.delete_shader(sh);
                }
                if !gl.get_program_link_status(program) {
                    let log = gl.get_program_info_log(program);
                    gl.delete_program(program);
                    return Err(format!("compositor program: {log}"));
                }
                Ok(program)
            };
            let quad = link(QUAD_VERTEX, QUAD_FRAGMENT)?;
            // The mix covers the whole viewport: the quad's vertex shader with the full rectangle.
            let mix = link(&QUAD_VERTEX.replace("uniform vec4 u_rect;", "const vec4 u_rect = vec4(-1.0, 1.0, 1.0, -1.0);"), MIX_FRAGMENT)?;
            let vao = gl.create_vertex_array()?;
            let fbo = gl.create_framebuffer()?;
            let mut tex = Vec::new();
            for _ in 0..2 {
                let t = gl.create_texture()?;
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                params(gl, 0);
                tex.push(t);
            }
            gl_err(gl, "setting up the pencil compositor")?;
            Ok(LayerGl { quad, mix, vao, fbo, over: tex[0], max: tex[1], size: [0, 0] })
        }
    }
}
