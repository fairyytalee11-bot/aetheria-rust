//! OpenGL ES 2.0 renderer. Draws streamed world chunks, entities, effects and the UI.
//! The renderer links only against the libraries that exist on every Android device.

#![allow(non_snake_case)]

use crate::game::{EKind, Game, Player, Screen};
use crate::math::{clamp, lerp, rgba, Mat4, V3};
use crate::mesh::{MeshBuilder, WorldVertex};
use crate::colossi;
use crate::mobs;
use crate::ui::{UiBatch, UiVertex};
use crate::world;
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::ptr;

const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
const GL_DEPTH_BUFFER_BIT: u32 = 0x0100;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_BLEND: u32 = 0x0BE2;
const GL_LEQUAL: u32 = 0x0203;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_ONE: u32 = 0x0001;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
const GL_DYNAMIC_DRAW: u32 = 0x88E8;
const GL_STATIC_DRAW: u32 = 0x88E4;
const GL_FLOAT: u32 = 0x1406;
const GL_UNSIGNED_SHORT: u32 = 0x1403;
const GL_TRIANGLES: u32 = 0x0004;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_FALSE: u8 = 0;
const GL_TRUE: u8 = 1;

#[cfg_attr(target_os = "android", link(name = "GLESv2"))]
extern "C" {
    fn glGetError() -> u32;
    fn glGetString(name: u32) -> *const c_char;
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glDepthMask(flag: u8);
    fn glDepthFunc(func: u32);
    fn glBlendFunc(sf: u32, df: u32);
    fn glCreateShader(ty: u32) -> u32;
    fn glShaderSource(shader: u32, count: i32, string: *const *const c_char, length: *const i32);
    fn glCompileShader(shader: u32);
    fn glGetShaderiv(shader: u32, pname: u32, params: *mut i32);
    fn glGetShaderInfoLog(shader: u32, maxlen: i32, len: *mut i32, log: *mut c_char);
    fn glCreateProgram() -> u32;
    fn glAttachShader(program: u32, shader: u32);
    fn glLinkProgram(program: u32);
    fn glGetProgramiv(program: u32, pname: u32, params: *mut i32);
    fn glGetProgramInfoLog(program: u32, maxlen: i32, len: *mut i32, log: *mut c_char);
    fn glUseProgram(program: u32);
    fn glGetUniformLocation(program: u32, name: *const c_char) -> i32;
    fn glUniformMatrix4fv(loc: i32, count: i32, transpose: u8, value: *const f32);
    fn glUniform4f(loc: i32, a: f32, b: f32, c: f32, d: f32);
    fn glUniform3f(loc: i32, a: f32, b: f32, c: f32);
    fn glUniform2f(loc: i32, a: f32, b: f32);
    fn glUniform1f(loc: i32, v: f32);
    fn glGetAttribLocation(program: u32, name: *const c_char) -> i32;
    fn glVertexAttribPointer(index: u32, size: i32, ty: u32, normalized: u8, stride: i32, ptr: *const c_void);
    fn glEnableVertexAttribArray(index: u32);
    fn glGenBuffers(n: i32, buffers: *mut u32);
    fn glBindBuffer(target: u32, buffer: u32);
    fn glBufferData(target: u32, size: isize, data: *const c_void, usage: u32);
    fn glDrawElements(mode: u32, count: i32, ty: u32, indices: *const c_void);
    fn glDrawArrays(mode: u32, first: i32, count: i32);
    fn glDeleteBuffers(n: i32, buffers: *const u32);
    fn glDeleteShader(shader: u32);
}

const WORLD_VS: &str = r#"#version 100
attribute vec3 a_pos;
attribute vec3 a_norm;
attribute vec4 a_color;
attribute float a_mat;
attribute vec2 a_uv;
uniform mat4 u_mvp;
uniform vec3 u_cam_pos;
varying vec3 v_norm;
varying vec4 v_color;
varying float v_dist;
varying vec3 v_rel;
varying float v_mat;
varying vec2 v_uv;
varying vec2 v_attr_uv;
varying vec3 v_wpos;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    v_norm = a_norm;
    v_color = a_color;
    v_rel = a_pos - u_cam_pos;
    v_dist = length(v_rel);
    v_wpos = a_pos;
    v_mat = a_mat;
    v_attr_uv = a_uv;
    // World-projected UVs like the HTML geometry builder (0.3 tiles per metre).
    vec3 an = abs(a_norm);
    v_uv = (an.y >= an.x && an.y >= an.z) ? a_pos.xz * 0.30 : (an.x >= an.z ? a_pos.zy * 0.30 : a_pos.xy * 0.30);
}
"#;

const WORLD_FS: &str = r#"#version 100
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec3 v_norm;
varying vec4 v_color;
varying float v_dist;
varying vec3 v_rel;
varying float v_mat;
varying vec2 v_uv;
varying vec2 v_attr_uv;
varying vec3 v_wpos;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_ambient;
uniform vec3 u_fog_color;
uniform vec2 u_fog;
uniform vec3 u_cam_pos;
uniform float u_time;
uniform vec2 u_cull;
float hash21(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
float fbm(vec2 p) {
    float a = 0.5;
    float s = 0.0;
    float n = 0.0;
    for (int i = 0; i < 4; i++) {
        s += a * vnoise(p);
        n += a;
        a *= 0.5;
        p = p * 2.03 + vec2(11.7, 7.3);
    }
    return s / n;
}
// ---- procedural surface textures (ports of the HTML ground / masonry / shingle / plaster / bark / rock / leaf maps) ----
vec3 texGround(vec2 uv) {
    float n = fbm(uv * 8.0);
    float g = fbm(uv * 64.0);
    float s = max(fbm(vec2(uv.x * 96.0, uv.y * 12.0)), fbm(vec2(uv.x * 12.0, uv.y * 96.0)));
    float blade = s > 0.66 ? 0.10 : 0.0;
    float pb = fbm(uv * 32.0);
    float peb = pb > 0.72 ? (pb - 0.72) * 1.4 : 0.0;
    float l = 0.74 + (n - 0.5) * 0.80 + (g - 0.5) * 0.45 + blade * 1.0 + peb * 0.6;
    return vec3(l, l * (1.01 + blade * 0.08), l * 0.94);
}
vec3 texMasonry(vec2 uv) {
    float rows = 8.0;
    float row = floor(uv.y * rows);
    float by = fract(uv.y * rows);
    float off = mod(row, 2.0) * 0.5;
    float cx = uv.x * 4.0 + off;
    float col = floor(cx);
    float bx = fract(cx);
    float w = (fbm(uv * 24.0) - 0.5) * 0.06;
    float ex = min(bx, 1.0 - bx) + w;
    float ey = min(by, 1.0 - by) * 0.5 + w;
    float mortar = (ex < 0.035 || ey < 0.035) ? 1.0 : 0.0;
    float tone = 0.74 + hash21(vec2(mod(col, 4.0), row)) * 0.24;
    float n = fbm(uv * 32.0);
    float pit = fbm(uv * 64.0) > 0.7 ? 0.86 : 1.0;
    float bevel = by < 0.14 ? 1.10 : (by > 0.84 ? 0.84 : (bx < 0.07 ? 1.06 : (bx > 0.93 ? 0.88 : 1.0)));
    float moss = (fbm(uv * 5.0) > 0.62 && (mortar > 0.5 || by > 0.75)) ? 1.0 : 0.0;
    float l = mortar > 0.5 ? 0.48 + n * 0.08 : tone * (0.82 + 0.2 * n) * bevel * pit;
    return vec3(l * mix(1.0, 0.84, moss), l * 0.98, l * mix(0.94, 0.72, moss));
}
vec3 texShingle(vec2 uv) {
    float rows = 10.0;
    float row = floor(uv.y * rows);
    float by = fract(uv.y * rows);
    float cx = uv.x * 8.0 + mod(row, 2.0) * 0.5;
    float col = floor(cx);
    float bx = fract(cx);
    float rnd = by > 0.72 ? pow(abs(bx - 0.5) * 2.0, 2.0) * 0.28 : 0.0;
    float gap = (bx < 0.05 || by > 0.93 - rnd) ? 1.0 : 0.0;
    float l = gap > 0.5 ? 0.42 : (0.74 + hash21(vec2(mod(col, 8.0), row)) * 0.24) * (0.80 + by * 0.32) * (0.92 + fbm(uv * 40.0) * 0.16);
    return vec3(l, l * 0.97, l * 0.94);
}
vec3 texPlaster(vec2 uv) {
    float n = fbm(uv * 6.0);
    float g = fbm(uv * 80.0);
    float crack = (1.0 - abs(fbm(uv * 9.0) * 2.0 - 1.0) > 0.965) ? 0.80 : 1.0;
    float l = (0.88 + (n - 0.5) * 0.40 + (g - 0.5) * 0.22) * crack;
    return vec3(l, l * 0.985, l * 0.95);
}
vec3 texWood(vec2 uv) {
    float n = fbm(vec2(uv.x * 12.0, uv.y * 3.0));
    float n2 = fbm(vec2(uv.x * 48.0, uv.y * 6.0));
    float plank = fract(uv.x * 4.0) < 0.04 ? 0.6 : 1.0;
    float l = (0.60 + n * 0.45 - (n2 > 0.62 ? 0.18 : 0.0)) * plank;
    return vec3(l, l * 0.96, l * 0.90);
}
vec3 texRock(vec2 uv) {
    float n = fbm(uv * 6.0);
    float r = 1.0 - abs(fbm(uv * 10.0) * 2.0 - 1.0);
    float crack = r > 0.93 ? 0.5 : 1.0;
    float l = (0.62 + n * 0.42) * crack;
    return vec3(l, l * 0.98, l * 0.95);
}
vec3 texLeaf(vec2 uv) {
    float n = fbm(uv * 16.0);
    float g = fbm(uv * 48.0);
    float l = 0.72 + n * 0.30 + (g - 0.5) * 0.20;
    return vec3(l, l, l * 0.96);
}
float fogAmt() {
    float f = clamp((v_dist - u_fog.x) / (u_fog.y - u_fog.x), 0.0, 1.0);
    return f * f * (3.0 - 2.0 * f);
}
void main() {
    vec4 base = v_color;
    vec3 col = base.rgb;
    float alpha = base.a;
    float mat = v_mat;
    // ---- distance culling for grass tufts (13) and small detail (14): LOD distance settings ----
    float horiz = length(v_wpos.xz - u_cam_pos.xz);
    if (mat > 12.5 && mat < 13.5) {
        if (horiz > u_cull.x) discard;
    } else if (mat > 13.5 && mat < 14.5) {
        if (horiz > u_cull.y) discard;
    }
    // ---- unlit materials: additive glows (8) and fogged emissive parts (9) ----
    if (mat > 7.5 && mat < 9.5) {
        if (mat < 8.5) {
            gl_FragColor = vec4(col, alpha);
            return;
        }
        gl_FragColor = vec4(mix(col, u_fog_color, fogAmt() * 0.6), alpha);
        return;
    }
    // ---- water: four wave trains, Fresnel sky reflection, sun glint and sparkles (HTML M.water) ----
    if (mat > 9.5 && mat < 10.5) {
        vec2 p = v_wpos.xz;
        float t = u_time;
        float a1 = p.x * 0.31 + t * 1.3;
        float a2 = p.y * 0.27 - t * 1.1;
        float a3 = (p.x + p.y) * 0.52 + t * 1.9;
        float a4 = (p.x - p.y * 1.3) * 0.9 - t * 2.4;
        float dx = cos(a1) * 0.31 + cos(a3) * 0.52 + cos(a4) * 0.9;
        float dz = cos(a2) * 0.27 + cos(a3) * 0.52 - cos(a4) * 1.17;
        vec3 n = normalize(vec3(dx * -0.1, 1.0, dz * -0.1));
        vec3 V = normalize(u_cam_pos - v_wpos);
        float fres = pow(1.0 - clamp(dot(n, V), 0.0, 1.0), 4.0);
        vec3 H = normalize(u_sun_dir + V);
        float spec = pow(max(dot(n, H), 0.0), 220.0);
        vec3 deep = vec3(0.055, 0.228, 0.353);
        vec3 shallow = vec3(0.227, 0.604, 0.690);
        vec3 basec = mix(deep, shallow, (sin(a3) * 0.5 + 0.5) * 0.6);
        vec3 skyRef = mix(u_fog_color, vec3(0.56, 0.71, 0.88), 0.55);
        col = mix(basec, skyRef, fres * 0.85) + u_sun_color * spec * 2.2;
        vec2 cell = floor(p * 2.2) + floor(t * 3.0);
        float sp = step(0.985, fract(sin(dot(cell, vec2(12.9, 78.2))) * 4375.5));
        col += u_sun_color * sp * 0.30;
        alpha = clamp(0.74 + fres * 0.24, 0.0, 0.96) * alpha;
        gl_FragColor = vec4(mix(col, u_fog_color, fogAmt()), alpha);
        return;
    }
    // ---- waterfall: additive streaks flowing down, soft edges (HTML M.waterfall) ----
    if (mat > 10.5 && mat < 11.5) {
        vec2 u = v_attr_uv;
        float streak = fract(u.y * 7.0 - u_time * 1.9 + sin(u.x * 31.0 + u_time * 0.4) * 0.8);
        float edge = smoothstep(0.0, 0.28, u.x) * smoothstep(0.0, 0.28, 1.0 - u.x);
        float s = sin(u.x * 46.0 + u_time * 0.4) * 0.5 + 0.6;
        float fall = smoothstep(0.0, 0.06, u.y) * (1.0 - smoothstep(0.80, 1.0, u.y) * 0.5);
        vec3 c = vec3(0.75, 0.92, 1.0) * (streak * 0.6 + 0.4) * s * edge * fall;
        gl_FragColor = vec4(c * base.rgb, edge * 0.85 * alpha);
        return;
    }
    // ---- portal: additive rotating swirl with a bright ring (HTML M.portal) ----
    if (mat > 11.5 && mat < 12.5) {
        vec2 p = v_attr_uv * 2.0 - 1.0;
        float r = length(p);
        float rot = u_time * 1.2;
        float cr = cos(rot);
        float sr = sin(rot);
        vec2 q = vec2(p.x * cr - p.y * sr, p.x * sr + p.y * cr);
        float sw = sin(q.x * 7.0 + r * 10.0 - u_time * 3.0) * 0.5 + 0.5;
        float edge = 1.0 - smoothstep(0.6, 1.0, r);
        float ring = smoothstep(0.72, 0.82, r) * (1.0 - smoothstep(0.88, 0.98, r));
        vec3 c = mix(vec3(0.2, 0.5, 1.0), vec3(0.95, 0.5, 1.0), sw) * (edge * 0.9 + ring * 2.0);
        float al = edge * (sw * 0.5 + 0.5) + ring;
        gl_FragColor = vec4(c * base.rgb, clamp(al, 0.0, 1.0) * alpha);
        return;
    }
    // ---- crystal (15): cut gem with a bright fresnel rim, sun glint and a slow inner pulse ----
    if (mat > 14.5) {
        vec3 V = normalize(u_cam_pos - v_wpos);
        vec3 nc = normalize(v_norm + vec3(0.0, 0.0001, 0.0));
        float fres = pow(1.0 - clamp(dot(nc, V), 0.0, 1.0), 2.4);
        float spec = pow(max(dot(nc, normalize(u_sun_dir + V)), 0.0), 42.0);
        float pulse = 0.86 + 0.14 * sin(u_time * 1.7 + v_wpos.x * 0.31 + v_wpos.z * 0.27);
        float diff = max(dot(nc, u_sun_dir), 0.0) * 0.5 + 0.5;
        vec3 c = col * (0.58 + 0.52 * diff) * pulse;
        c += vec3(0.70, 0.94, 1.0) * fres * 0.62 * pulse;
        c += u_sun_color * spec * 0.95;
        c *= 0.88 + 0.12 * sin(v_wpos.x * 0.9 + v_wpos.y * 1.3 + v_wpos.z * 0.7);
        gl_FragColor = vec4(mix(c, u_fog_color, fogAmt() * 0.55), alpha);
        return;
    }
    // ---- lit materials: hemisphere ambient, wrap sun, bounce light and texture ----
    if (dot(v_norm, v_norm) > 0.05) {
        vec3 n = normalize(v_norm);
        float diff = max(dot(n, u_sun_dir), 0.0);
        float wrap = max(dot(n, u_sun_dir) * 0.6 + 0.4, 0.0);
        float sky = 0.5 + 0.5 * n.y;
        vec3 amb = u_ambient * mix(0.70, 1.0, sky);
        vec3 bounce = vec3(0.10, 0.07, 0.03) * (1.0 - sky) * u_sun_color;
        col *= amb * 0.94 + u_sun_color * (diff * 0.70 + wrap * 0.22) + bounce;
        col = max(col, v_color.rgb * 0.30);
        // fine surface grain so terrain, stone and foliage are not flat colour
        vec2 q = v_rel.xz * 0.55 + vec2(v_rel.y * 0.31, v_rel.y * 0.17);
        float g = vnoise(q) * 0.6 + vnoise(q * 2.7 + 11.0) * 0.4;
        col *= 0.92 + 0.16 * g;
    }
    vec3 tex = vec3(1.0);
    if (mat > 0.5 && mat < 1.5) {
        tex = texGround(v_uv);
    } else if (mat > 1.5 && mat < 2.5) {
        tex = texMasonry(v_uv);
    } else if (mat > 2.5 && mat < 3.5) {
        tex = texShingle(v_uv);
    } else if (mat > 3.5 && mat < 4.5) {
        tex = texPlaster(v_uv);
    } else if (mat > 4.5 && mat < 5.5) {
        tex = texWood(v_uv);
    } else if (mat > 5.5 && mat < 6.5) {
        tex = texRock(v_uv);
    } else if ((mat > 6.5 && mat < 7.5) || (mat > 12.5 && mat < 13.5)) {
        tex = texLeaf(v_uv);
    }
    col *= tex * 1.34;
    gl_FragColor = vec4(mix(col, u_fog_color, fogAmt()), alpha);
}
"#;

const UI_VS: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec4 a_color;
uniform vec2 u_screen;
varying vec4 v_color;
void main() {
    vec2 p = vec2(a_pos.x / u_screen.x * 2.0 - 1.0, 1.0 - a_pos.y / u_screen.y * 2.0);
    gl_Position = vec4(p, 0.0, 1.0);
    v_color = a_color;
}
"#;
const UI_FS: &str = r#"#version 100
precision mediump float;
varying vec4 v_color;
void main() { gl_FragColor = v_color; }
"#;

fn cstr(s: &'static str) -> *const c_char {
    s.as_ptr() as *const c_char
}

unsafe fn compile_shader(ty: u32, src: &str) -> Result<u32, String> {
    let sh = glCreateShader(ty);
    let ptr = src.as_ptr() as *const c_char;
    let len = src.len() as i32;
    glShaderSource(sh, 1, &ptr, &len);
    glCompileShader(sh);
    let mut ok = 0i32;
    glGetShaderiv(sh, GL_COMPILE_STATUS, &mut ok);
    if ok == 0 {
        let mut buf = [0u8; 1024];
        let mut len = 0i32;
        glGetShaderInfoLog(sh, buf.len() as i32, &mut len, buf.as_mut_ptr() as *mut c_char);
        let end = (len as usize).min(buf.len());
        return Err(format!("shader compile failed: {}", String::from_utf8_lossy(&buf[..end])));
    }
    Ok(sh)
}

unsafe fn link_program(vs: &str, fs: &str) -> Result<u32, String> {
    let v = compile_shader(GL_VERTEX_SHADER, vs)?;
    let f = compile_shader(GL_FRAGMENT_SHADER, fs)?;
    let p = glCreateProgram();
    glAttachShader(p, v);
    glAttachShader(p, f);
    glLinkProgram(p);
    let mut ok = 0i32;
    glGetProgramiv(p, GL_LINK_STATUS, &mut ok);
    if ok == 0 {
        let mut buf = [0u8; 1024];
        let mut len = 0i32;
        glGetProgramInfoLog(p, buf.len() as i32, &mut len, buf.as_mut_ptr() as *mut c_char);
        let end = (len as usize).min(buf.len());
        return Err(format!("program link failed: {}", String::from_utf8_lossy(&buf[..end])));
    }
    glDeleteShader(v);
    glDeleteShader(f);
    Ok(p)
}

struct GpuChunk {
    vbo: u32,
    ibo: u32,
    count: i32,
}

pub struct Renderer {
    world_prog: u32,
    ui_prog: u32,
    a_w_pos: i32,
    a_w_norm: i32,
    a_w_color: i32,
    a_w_mat: i32,
    a_w_uv: i32,
    a_u_pos: i32,
    a_u_color: i32,
    u_mvp: i32,
    u_sun_dir: i32,
    u_sun_color: i32,
    u_ambient: i32,
    u_fog_color: i32,
    u_fog: i32,
    u_cam_pos: i32,
    u_time: i32,
    u_cull: i32,
    u_screen: i32,
    dyn_vbo: u32,
    ui_vbo: u32,
    chunks: HashMap<(i32, i32), GpuChunk>,
    last_generation: u64,
    last_generation_known: bool,
    last_gfx: u32,
    last_gfx_known: bool,
    opaque: Vec<WorldVertex>,
    alpha: Vec<WorldVertex>,
    distant: Vec<WorldVertex>,
    /// Additive geometry: glows, particles, rings and ribbons (SRC_ALPHA, ONE).
    glow: Vec<WorldVertex>,
    ui_batch: UiBatch,
}

impl Renderer {
    pub fn new() -> Result<Renderer, String> {
        unsafe {
            let version = glGetString(0x1F02);
            let rend = glGetString(0x1F01);
            let vs = if version.is_null() { "?".to_string() } else { std::ffi::CStr::from_ptr(version as *const c_char).to_string_lossy().to_string() };
            let rs = if rend.is_null() { "?".to_string() } else { std::ffi::CStr::from_ptr(rend as *const c_char).to_string_lossy().to_string() };
            crate::android::log(&format!("GL: {rs} / {vs}"));
            let world_prog = link_program(WORLD_VS, WORLD_FS)?;
            let ui_prog = link_program(UI_VS, UI_FS)?;
            let mut dyn_vbo = 0u32;
            let mut ui_vbo = 0u32;
            glGenBuffers(1, &mut dyn_vbo);
            glGenBuffers(1, &mut ui_vbo);
            Ok(Renderer {
                world_prog,
                ui_prog,
                a_w_pos: glGetAttribLocation(world_prog, cstr("a_pos\0")),
                a_w_norm: glGetAttribLocation(world_prog, cstr("a_norm\0")),
                a_w_color: glGetAttribLocation(world_prog, cstr("a_color\0")),
                a_w_mat: glGetAttribLocation(world_prog, cstr("a_mat\0")),
                a_w_uv: glGetAttribLocation(world_prog, cstr("a_uv\0")),
                a_u_pos: glGetAttribLocation(ui_prog, cstr("a_pos\0")),
                a_u_color: glGetAttribLocation(ui_prog, cstr("a_color\0")),
                u_mvp: glGetUniformLocation(world_prog, cstr("u_mvp\0")),
                u_sun_dir: glGetUniformLocation(world_prog, cstr("u_sun_dir\0")),
                u_sun_color: glGetUniformLocation(world_prog, cstr("u_sun_color\0")),
                u_ambient: glGetUniformLocation(world_prog, cstr("u_ambient\0")),
                u_fog_color: glGetUniformLocation(world_prog, cstr("u_fog_color\0")),
                u_fog: glGetUniformLocation(world_prog, cstr("u_fog\0")),
                u_cam_pos: glGetUniformLocation(world_prog, cstr("u_cam_pos\0")),
                u_time: glGetUniformLocation(world_prog, cstr("u_time\0")),
                u_cull: glGetUniformLocation(world_prog, cstr("u_cull\0")),
                u_screen: glGetUniformLocation(ui_prog, cstr("u_screen\0")),
                dyn_vbo,
                ui_vbo,
                chunks: HashMap::new(),
                last_generation: 0,
                last_generation_known: false,
                last_gfx: 0,
                last_gfx_known: false,
                opaque: Vec::with_capacity(18_000),
                alpha: Vec::with_capacity(8_000),
                distant: Vec::with_capacity(8_000),
                glow: Vec::with_capacity(6_000),
                ui_batch: UiBatch::new(),
            })
        }
    }

    fn clear_chunks(&mut self) {
        unsafe {
            for (_, c) in self.chunks.drain() {
                glDeleteBuffers(1, &c.vbo);
                glDeleteBuffers(1, &c.ibo);
            }
        }
    }

    fn ensure_chunks(&mut self, g: &Game) {
        if !self.last_generation_known || self.last_generation != g.world_generation {
            self.clear_chunks();
            self.last_generation_known = true;
            self.last_generation = g.world_generation;
        }
        // Grass density changes the chunk mesh, so rebuild when the tuning version moves.
        if !self.last_gfx_known || self.last_gfx != g.gfx_ver {
            self.clear_chunks();
            self.last_gfx_known = true;
            self.last_gfx = g.gfx_ver;
        }
        let focus = g.focus_point();
        let pcx = (focus.x / world::CHUNK).floor() as i32;
        let pcz = (focus.z / world::CHUNK).floor() as i32;
        let r = g.load_radius().clamp(3, 6);
        let mut missing: Vec<(i32, i32, i32)> = Vec::new();
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz > r * r + 3 {
                    continue;
                }
                let key = (pcx + dx, pcz + dz);
                if !self.chunks.contains_key(&key) {
                    missing.push((dx * dx + dz * dz, key.0, key.1));
                }
            }
        }
        missing.sort_unstable();
        // Build faster during the title pre-render wait.
        let quota = if g.prerender.is_some() { 10 } else if self.chunks.is_empty() { 30 } else { 3 };
        for (d2, cx, cz) in missing.into_iter().take(quota) {
            let mesh = world::build_chunk(cx, cz);
            if mesh.verts.is_empty() || mesh.idx.is_empty() {
                continue;
            }
            let mut vbo = 0u32;
            let mut ibo = 0u32;
            unsafe {
                glGenBuffers(1, &mut vbo);
                glGenBuffers(1, &mut ibo);
                glBindBuffer(GL_ARRAY_BUFFER, vbo);
                glBufferData(GL_ARRAY_BUFFER, (mesh.verts.len() * std::mem::size_of::<WorldVertex>()) as isize, mesh.verts.as_ptr() as *const c_void, GL_STATIC_DRAW);
                glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, ibo);
                glBufferData(GL_ELEMENT_ARRAY_BUFFER, (mesh.idx.len() * 2) as isize, mesh.idx.as_ptr() as *const c_void, GL_STATIC_DRAW);
            }
            self.chunks.insert((cx, cz), GpuChunk { vbo, ibo, count: mesh.idx.len() as i32 });
            let _ = d2;
        }
        // Unload distant chunks.
        let keep = r + 1;
        let mut drop_keys = Vec::new();
        for &(cx, cz) in self.chunks.keys() {
            if (cx - pcx).abs() > keep || (cz - pcz).abs() > keep {
                drop_keys.push((cx, cz));
            }
        }
        for k in drop_keys {
            if let Some(c) = self.chunks.remove(&k) {
                unsafe {
                    glDeleteBuffers(1, &c.vbo);
                    glDeleteBuffers(1, &c.ibo);
                }
            }
        }
    }

    fn set_world_attribs(&self) {
        unsafe {
            let stride = std::mem::size_of::<WorldVertex>() as i32;
            if self.a_w_pos >= 0 {
                glEnableVertexAttribArray(self.a_w_pos as u32);
                glVertexAttribPointer(self.a_w_pos as u32, 3, GL_FLOAT, GL_FALSE, stride, 0 as *const c_void);
            }
            if self.a_w_norm >= 0 {
                glEnableVertexAttribArray(self.a_w_norm as u32);
                glVertexAttribPointer(self.a_w_norm as u32, 3, GL_FLOAT, GL_FALSE, stride, 12 as *const c_void);
            }
            if self.a_w_color >= 0 {
                glEnableVertexAttribArray(self.a_w_color as u32);
                glVertexAttribPointer(self.a_w_color as u32, 4, GL_FLOAT, GL_FALSE, stride, 24 as *const c_void);
            }
            if self.a_w_mat >= 0 {
                glEnableVertexAttribArray(self.a_w_mat as u32);
                glVertexAttribPointer(self.a_w_mat as u32, 1, GL_FLOAT, GL_FALSE, stride, 40 as *const c_void);
            }
            if self.a_w_uv >= 0 {
                glEnableVertexAttribArray(self.a_w_uv as u32);
                glVertexAttribPointer(self.a_w_uv as u32, 2, GL_FLOAT, GL_FALSE, stride, 44 as *const c_void);
            }
        }
    }

    fn upload_verts(&mut self, which: u32, verts: &[WorldVertex]) {
        unsafe {
            glBindBuffer(GL_ARRAY_BUFFER, which);
            if verts.is_empty() {
                glBufferData(GL_ARRAY_BUFFER, 0, ptr::null(), GL_DYNAMIC_DRAW);
            } else {
                glBufferData(GL_ARRAY_BUFFER, (verts.len() * std::mem::size_of::<WorldVertex>()) as isize, verts.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
            }
        }
    }

    pub fn render(&mut self, g: &Game, w: i32, h: i32) {
        if w <= 1 || h <= 1 {
            return;
        }
        self.ensure_chunks(g);
        let pal = &g.sky;
        unsafe {
            glViewport(0, 0, w, h);
            glClearColor(pal.fog[0], pal.fog[1], pal.fog[2], 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            // ---- sky (2D) ----
            self.ui_batch.clear();
            g.build_sky(&mut self.ui_batch);
            let sky_len = self.ui_batch.v.len();
            draw_ui_slice(self.ui_prog, self.ui_vbo, self.a_u_pos, self.a_u_color, self.u_screen, &self.ui_batch.v[..sky_len], w as f32, h as f32);

            // ---- build entity geometry for this frame ----
            self.opaque.clear();
            self.alpha.clear();
            self.distant.clear();
            self.glow.clear();
            build_dynamic(g, &mut self.opaque, &mut self.alpha, &mut self.distant, &mut self.glow);
            let opaque_verts = std::mem::take(&mut self.opaque);
            let alpha_verts = std::mem::take(&mut self.alpha);
            let distant_verts = std::mem::take(&mut self.distant);
            let glow_verts = std::mem::take(&mut self.glow);
            let vt_size = std::mem::size_of::<WorldVertex>() as isize;

            // ---- world program + shared uniforms ----
            glUseProgram(self.world_prog);
            let vp: Mat4 = g.view_proj;
            glUniformMatrix4fv(self.u_mvp, 1, GL_FALSE, vp.m.as_ptr());
            glUniform3f(self.u_sun_dir, pal.sun_dir.x, pal.sun_dir.y, pal.sun_dir.z);
            glUniform3f(self.u_sun_color, pal.sun_color[0], pal.sun_color[1], pal.sun_color[2]);
            glUniform3f(self.u_ambient, pal.ambient[0], pal.ambient[1], pal.ambient[2]);
            glUniform3f(self.u_fog_color, pal.fog[0], pal.fog[1], pal.fog[2]);
            let (fog_a, fog_b) = g.fog_range();
            glUniform2f(self.u_fog, fog_a, fog_b);
            glUniform3f(self.u_cam_pos, g.cam_pos.x, g.cam_pos.y, g.cam_pos.z);
            glUniform1f(self.u_time, g.time);
            glUniform2f(self.u_cull, g.grass_dist, g.detail_dist);
            glEnable(GL_DEPTH_TEST);
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // ---- static chunks ----
            for c in self.chunks.values() {
                glBindBuffer(GL_ARRAY_BUFFER, c.vbo);
                self.set_world_attribs();
                glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, c.ibo);
                glDrawElements(GL_TRIANGLES, c.count, GL_UNSIGNED_SHORT, ptr::null());
            }

            // ---- opaque dynamic geometry (player, foes, NPC, loot, sky isles, beacons) ----
            if !opaque_verts.is_empty() {
                glBindBuffer(GL_ARRAY_BUFFER, self.dyn_vbo);
                glBufferData(GL_ARRAY_BUFFER, opaque_verts.len() as isize * vt_size, opaque_verts.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
                self.set_world_attribs();
                glDrawArrays(GL_TRIANGLES, 0, opaque_verts.len() as i32);
            }

            // ---- sky colossi: light fog so the leviathan reads at range ----
            if !distant_verts.is_empty() {
                glUniform2f(self.u_fog, 700.0, 2600.0);
                glBindBuffer(GL_ARRAY_BUFFER, self.dyn_vbo);
                glBufferData(GL_ARRAY_BUFFER, distant_verts.len() as isize * vt_size, distant_verts.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
                self.set_world_attribs();
                glDrawArrays(GL_TRIANGLES, 0, distant_verts.len() as i32);
                glUniform2f(self.u_fog, fog_a, fog_b);
            }

            // ---- transparent geometry: water, shadows, rings, particles, glows ----
            if !alpha_verts.is_empty() {
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                glDepthMask(0);
                glBindBuffer(GL_ARRAY_BUFFER, self.dyn_vbo);
                glBufferData(GL_ARRAY_BUFFER, alpha_verts.len() as isize * vt_size, alpha_verts.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
                self.set_world_attribs();
                glDrawArrays(GL_TRIANGLES, 0, alpha_verts.len() as i32);
                glDepthMask(1);
            }

            // ---- additive geometry: soft glows, particles, rings and ribbon trails ----
            if !glow_verts.is_empty() {
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                glDepthMask(0);
                glBindBuffer(GL_ARRAY_BUFFER, self.dyn_vbo);
                glBufferData(GL_ARRAY_BUFFER, glow_verts.len() as isize * vt_size, glow_verts.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
                self.set_world_attribs();
                glDrawArrays(GL_TRIANGLES, 0, glow_verts.len() as i32);
                glDepthMask(1);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            }
            self.opaque = opaque_verts;
            self.alpha = alpha_verts;
            self.distant = distant_verts;
            self.glow = glow_verts;
            self.opaque.clear();
            self.alpha.clear();
            self.distant.clear();
            self.glow.clear();

            // ---- HUD / menus (2D over everything; the sky part stays behind the world) ----
            g.build_ui(&mut self.ui_batch);
            let ui_tail = &self.ui_batch.v[sky_len.min(self.ui_batch.v.len())..];
            draw_ui_slice(self.ui_prog, self.ui_vbo, self.a_u_pos, self.a_u_color, self.u_screen, ui_tail, w as f32, h as f32);
            glEnable(GL_DEPTH_TEST);
            glDepthMask(1);
            glDisable(GL_BLEND);
            let _ = glGetError();
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.clear_chunks();
        unsafe {
            glDeleteBuffers(1, &self.dyn_vbo);
            glDeleteBuffers(1, &self.ui_vbo);
        }
    }
}

unsafe fn draw_ui_slice(prog: u32, vbo: u32, a_pos: i32, a_color: i32, u_screen: i32, verts: &[UiVertex], w: f32, h: f32) {
    if verts.is_empty() {
        return;
    }
    glUseProgram(prog);
    glUniform2f(u_screen, w, h);
    glDisable(GL_DEPTH_TEST);
    glDepthMask(0);
    glEnable(GL_BLEND);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glBindBuffer(GL_ARRAY_BUFFER, vbo);
    glBufferData(GL_ARRAY_BUFFER, (verts.len() * std::mem::size_of::<UiVertex>()) as isize, verts.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
    let stride = std::mem::size_of::<UiVertex>() as i32;
    if a_pos >= 0 {
        glEnableVertexAttribArray(a_pos as u32);
        glVertexAttribPointer(a_pos as u32, 2, GL_FLOAT, GL_FALSE, stride, 0 as *const c_void);
    }
    if a_color >= 0 {
        glEnableVertexAttribArray(a_color as u32);
        glVertexAttribPointer(a_color as u32, 4, GL_FLOAT, GL_FALSE, stride, 8 as *const c_void);
    }
    glDrawArrays(GL_TRIANGLES, 0, verts.len() as i32);
    glDepthMask(1);
    glEnable(GL_DEPTH_TEST);
}

// ---------------------------------------------------------------------------
// Dynamic geometry helpers
// ---------------------------------------------------------------------------

fn add_mb(out: &mut Vec<WorldVertex>, mb: MeshBuilder) {
    mb.finish().append_to(out);
}

fn lighten(c: [f32; 4], t: f32) -> [f32; 4] {
    let t = clamp(t, 0.0, 1.0);
    [lerp(c[0], 1.0, t), lerp(c[1], 0.95, t), lerp(c[2], 0.85, t), c[3]]
}

fn add_octahedron(out: &mut Vec<WorldVertex>, c: V3, rx: f32, ry: f32, rz: f32, col: [f32; 4]) {
    let top = c + V3::new(0.0, ry, 0.0);
    let bot = c - V3::new(0.0, ry, 0.0);
    let p = [
        c + V3::new(rx, 0.0, 0.0),
        c + V3::new(0.0, 0.0, rz),
        c - V3::new(rx, 0.0, 0.0),
        c - V3::new(0.0, 0.0, rz),
    ];
    let n = V3::ZERO;
    for i in 0..4 {
        let a = p[i];
        let b = p[(i + 1) % 4];
        for tri in [[top, a, b], [bot, b, a]] {
            out.push(WorldVertex::new(tri[0], n, col));
            out.push(WorldVertex::new(tri[1], n, col));
            out.push(WorldVertex::new(tri[2], n, col));
        }
    }
}

fn add_quad_flat(out: &mut Vec<WorldVertex>, a: V3, b: V3, c: V3, d: V3, col: [f32; 4], norm: V3) {
    out.push(WorldVertex::new(a, norm, col));
    out.push(WorldVertex::new(b, norm, col));
    out.push(WorldVertex::new(c, norm, col));
    out.push(WorldVertex::new(a, norm, col));
    out.push(WorldVertex::new(c, norm, col));
    out.push(WorldVertex::new(d, norm, col));
}

/// Soft round additive glow: a camera-facing fan with a bright center and zero alpha at the rim.
/// Gives the same look as the HTML glow sprite without any texture.
fn add_glow(out: &mut Vec<WorldVertex>, c: V3, right: V3, up: V3, size: f32, col: [f32; 4]) {
    let rim = [col[0], col[1], col[2], 0.0];
    let n = V3::ZERO;
    let segs = 12usize;
    let center = WorldVertex::new(c, n, col);
    let mut prev = c + (right * 1.0) * size;
    for i in 1..=segs {
        let a = i as f32 / segs as f32 * std::f32::consts::TAU;
        let next = c + (right * a.cos() + up * a.sin()) * size;
        out.push(center);
        out.push(WorldVertex::new(prev, n, rim));
        out.push(WorldVertex::new(next, n, rim));
        prev = next;
    }
}

/// Additive ribbon between trail points (newest first). Width and alpha taper to the tail.
fn add_trail(out: &mut Vec<WorldVertex>, pts: &[V3], cam: V3, width: f32, col: [f32; 4]) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let mut prev_l = V3::ZERO;
    let mut prev_r = V3::ZERO;
    let mut prev_c = [0.0f32; 4];
    for i in 0..n {
        let p = pts[i];
        let q = if i + 1 < n { pts[i + 1] } else { pts[i - 1] };
        let dir = (q - p).norm();
        let to_cam = (cam - p).norm();
        let side = dir.cross(to_cam).norm() * (width * (1.0 - i as f32 / (n - 1) as f32) * 0.5);
        let f = (1.0 - i as f32 / (n - 1) as f32).powi(2);
        let c = [col[0], col[1], col[2], col[3] * f];
        let l = p + side;
        let r = p - side;
        if i > 0 {
            let nrm = V3::ZERO;
            out.push(WorldVertex::new(prev_l, nrm, prev_c));
            out.push(WorldVertex::new(prev_r, nrm, prev_c));
            out.push(WorldVertex::new(r, nrm, c));
            out.push(WorldVertex::new(prev_l, nrm, prev_c));
            out.push(WorldVertex::new(r, nrm, c));
            out.push(WorldVertex::new(l, nrm, c));
        }
        prev_l = l;
        prev_r = r;
        prev_c = c;
    }
}

#[allow(dead_code)]
fn add_billboard(out: &mut Vec<WorldVertex>, c: V3, right: V3, up: V3, size: f32, col: [f32; 4]) {
    let r = right * size;
    let u = up * size;
    let n = V3::ZERO;
    let a = c - r - u;
    let b = c + r - u;
    let cc = c + r + u;
    let d = c - r + u;
    out.push(WorldVertex::new(a, n, col));
    out.push(WorldVertex::new(b, n, col));
    out.push(WorldVertex::new(cc, n, col));
    out.push(WorldVertex::new(a, n, col));
    out.push(WorldVertex::new(cc, n, col));
    out.push(WorldVertex::new(d, n, col));
}

fn add_shadow(out: &mut Vec<WorldVertex>, x: f32, z: f32, y: f32, rx: f32, rz: f32, alpha: f32) {
    // Soft two-ring drop shadow (inner dark, outer faint) for a smoother look.
    for (rad_mul, a_mul) in [(1.0, 1.0), (1.35, 0.35)] {
        let c = V3::new(x, y, z);
        let segs = 16;
        let col = [0.0, 0.0, 0.02, alpha * a_mul];
        let rrx = rx * rad_mul;
        let rrz = rz * rad_mul;
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let p0 = V3::new(x + a0.cos() * rrx, y, z + a0.sin() * rrz);
            let p1 = V3::new(x + a1.cos() * rrx, y, z + a1.sin() * rrz);
            out.push(WorldVertex::new(c, V3::ZERO, col));
            out.push(WorldVertex::new(p0, V3::ZERO, col));
            out.push(WorldVertex::new(p1, V3::ZERO, col));
        }
    }
}

fn add_ground_ring(out: &mut Vec<WorldVertex>, c: V3, radius: f32, thick: f32, col: [f32; 4], segs: usize) {
    let r0 = (radius - thick * 0.5).max(0.05);
    let r1 = radius + thick * 0.5;
    let n = V3::ZERO;
    for i in 0..segs {
        let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
        let a = V3::new(c.x + a0.cos() * r0, c.y, c.z + a0.sin() * r0);
        let b = V3::new(c.x + a0.cos() * r1, c.y, c.z + a0.sin() * r1);
        let d = V3::new(c.x + a1.cos() * r1, c.y, c.z + a1.sin() * r1);
        let e = V3::new(c.x + a1.cos() * r0, c.y, c.z + a1.sin() * r0);
        out.push(WorldVertex::new(a, n, col));
        out.push(WorldVertex::new(b, n, col));
        out.push(WorldVertex::new(d, n, col));
        out.push(WorldVertex::new(a, n, col));
        out.push(WorldVertex::new(d, n, col));
        out.push(WorldVertex::new(e, n, col));
    }
}

/// Water surface: a live wave grid tagged with MAT_WATER. Colour, Fresnel reflection, sun glint
/// and sparkles are computed in the fragment shader (HTML M.water).
fn add_water(out: &mut Vec<WorldVertex>, center: V3, time: f32, _sun_dir: V3) {
    let n = 10;
    let size = 2000.0;
    let cell = size / n as f32;
    let x0 = center.x - size * 0.5;
    let z0 = center.z - size * 0.5;
    let nrm = V3::UP;
    for j in 0..n {
        for i in 0..n {
            let wx = x0 + i as f32 * cell;
            let wz = z0 + j as f32 * cell;
            let wave = |x: f32, z: f32| -> f32 {
                ((time * 1.6 + x * 0.07 + z * 0.09).sin() * 0.20 + (x * 0.03 + z * 0.05 + time * 0.9).sin() * 0.14).max(-0.45)
            };
            let a = V3::new(wx, wave(wx, wz), wz);
            let b = V3::new(wx + cell, wave(wx + cell, wz), wz);
            let d = V3::new(wx + cell, wave(wx + cell, wz + cell), wz + cell);
            let e = V3::new(wx, wave(wx, wz + cell), wz + cell);
            let col = [1.0, 1.0, 1.0, 1.0];
            for p in [a, b, d, a, d, e] {
                out.push(WorldVertex::with_mat(p, nrm, col, crate::mesh::MAT_WATER));
            }
        }
    }
}

/// Camera-facing portal disc (MAT_PORTAL): UV 0..1 across the disc, swirl in the fragment shader.
fn add_portal_quad(out: &mut Vec<WorldVertex>, c: V3, right: V3, up: V3, size: f32, col: [f32; 4]) {
    let r = right * size;
    let u = up * size;
    let n = V3::ZERO;
    let p0 = c - r - u;
    let p1 = c + r - u;
    let p2 = c + r + u;
    let p3 = c - r + u;
    let m = crate::mesh::MAT_PORTAL;
    out.push(WorldVertex::special(p0, n, col, m, 0.0, 0.0));
    out.push(WorldVertex::special(p1, n, col, m, 1.0, 0.0));
    out.push(WorldVertex::special(p2, n, col, m, 1.0, 1.0));
    out.push(WorldVertex::special(p0, n, col, m, 0.0, 0.0));
    out.push(WorldVertex::special(p2, n, col, m, 1.0, 1.0));
    out.push(WorldVertex::special(p3, n, col, m, 0.0, 1.0));
}

fn limb(mb: &mut MeshBuilder, base: V3, r: V3, u: V3, f: V3, side_x: f32, joint_y: f32, angle: f32, half_w: f32, half_len: f32, half_d: f32, col: [f32; 4]) -> (V3, V3) {
    let joint = base + r * side_x + u * joint_y;
    let ay = (u * angle.cos() + f * angle.sin()) * half_len;
    let c = joint - ay;
    mb.box_axes(c, r * half_w, ay, f * half_d, col);
    (joint, joint - ay * 2.0)
}

fn build_player(out: &mut Vec<WorldVertex>, p: &Player, _time: f32) {
    let mut mb = MeshBuilder::new();
    let base = V3::new(p.pos.x, p.pos.y, p.pos.z);
    let f = V3::new(p.yaw.sin(), 0.0, p.yaw.cos()).norm();
    let r = V3::new(p.yaw.cos(), 0.0, -p.yaw.sin());
    let u = V3::UP;
    let speed = (p.vel.x * p.vel.x + p.vel.z * p.vel.z).sqrt();
    let move_f = clamp(speed / 6.0, 0.0, 1.25);
    let phase = p.anim_t * 9.0;
    let swing = phase.sin() * 0.62 * move_f.min(1.0);
    let mut arm_r = -swing * 0.85;
    let mut arm_l = swing * 0.85;
    let mut leg_l = swing;
    let mut leg_r = -swing;
    let mut lean = 0.06 * move_f;
    let mut bob = (phase * 2.0).sin().abs() * 0.045 * move_f;
    if p.fly {
        leg_l = 0.15;
        leg_r = -0.14;
        arm_l = -0.45;
        arm_r = 0.45;
        lean = 0.5;
        bob = 0.0;
    }
    if let Some(a) = &p.attack {
        let at = clamp(a.t / a.dur, 0.0, 1.0);
        let k = (at * std::f32::consts::PI).sin();
        arm_r = match a.kind {
            0 => 1.7 * k,
            1 => 0.35 * k + 1.35 * k,
            2 => 2.25 * k,
            _ => 1.35 * k,
        };
        arm_l = -0.55 * k;
        leg_l *= 0.35;
        leg_r *= 0.35;
        lean += 0.16 * k;
    }
    if p.dodge_t > 0.0 {
        lean = 0.75;
        leg_l = -0.5;
        leg_r = 0.55;
    }
    // Colors aligned with orig.html buildPlayer (shirt #2a3f8a, shirt2 #3d58b4, shirt3 #e8c040,
    // pants #2a2a3a, boots #4a2e1c, metal #c8d0dc, skin #e6bf9a, hair #3a2416, cape #a8201a).
    let tunic = rgba(0x2A3F8A, 1.0);
    let tunic_dark = rgba(0x3D58B4, 1.0);
    let pants = rgba(0x2A2A3A, 1.0);
    let skin = rgba(0xE6BF9A, 1.0);
    let boot = rgba(0x4A2E1C, 1.0);
    let leather = rgba(0x5A3A20, 1.0);
    let cape = rgba(0xA8201A, 1.0);
    let cape_dark = rgba(0x7C1712, 1.0);
    let gold = rgba(0xE8C040, 1.0);
    let hair = rgba(0x3A2416, 1.0);
    let metal = rgba(0xC8D0DC, 1.0);
    let metal_dark = rgba(0x8E96A6, 1.0);

    let off = |b: V3, rr: f32, uu: f32, ff: f32| b + r * rr + u * uu + f * ff;

    // ---- back gear: sword and long cape ----
    // bare sword strapped across the back; the hilt rises above the right shoulder
    let hilt = off(base, 0.36, 2.04 + bob, -0.31);
    let tip = off(base, -0.36, 0.74 + bob, -0.33);
    let sd = (hilt - tip).norm();
    let guard = hilt - sd * 0.38;
    mb.box_axes((tip + guard) * 0.5, sd * ((guard - tip).len() * 0.5), r * 0.075, f * 0.028, metal);
    mb.box_axes(guard, r * 0.24, sd * 0.045, f * 0.05, gold);
    mb.box_axes(guard + sd * 0.17, sd * 0.15, r * 0.04, f * 0.04, leather);
    mb.ellipsoid(hilt, V3::splat(0.07), 6, 3, gold, 0.0);
    // long cape from the shoulders down to the calves
    let cape_top = off(base, 0.0, 1.56 + bob, -0.17);
    let cape_dir = (f * (0.10 + 0.26 * move_f + if p.fly { 0.55 } else { 0.0 }) - u).norm();
    let cape_len = 0.68;
    let cc = cape_top + cape_dir * cape_len;
    mb.box_axes(cc, r * 0.34, cape_dir * cape_len, f * 0.04, cape);
    let hem = cape_top + cape_dir * (cape_len * 2.0 - 0.03);
    mb.box_axes(hem, r * 0.35, cape_dir * 0.045, f * 0.05, gold);
    mb.box_axes(off(base, 0.0, 1.53 + bob, -0.15), r * 0.39, u * 0.10, f * 0.06, cape_dark);

    // ---- torso ----
    // gold scarf wrapped at the neck
    mb.box_axes(off(base, 0.0, 1.53 + bob, 0.08 + lean * 0.15), r * 0.24, u * 0.065, f * 0.19, gold);
    mb.box_axes(off(base, 0.09, 1.44 + bob, -0.20), r * 0.07, u * 0.22, f * 0.04, gold);
    let torso_c = off(base, 0.0, 1.22 + bob, lean * 0.30);
    mb.box_axes(torso_c, r * 0.30, u * 0.34, f * 0.17, tunic);
    // tunic skirt over the hips with a gold hem
    mb.box_axes(off(base, 0.0, 0.80 + bob, lean * 0.20), r * 0.335, u * 0.13, f * 0.20, tunic_dark);
    mb.box_axes(off(base, 0.0, 0.675 + bob, lean * 0.20), r * 0.34, u * 0.035, f * 0.205, gold);
    // breastplate with a gold emblem
    mb.box_axes(off(base, 0.0, 1.25 + bob, 0.185 + lean * 0.30), r * 0.25, u * 0.24, f * 0.045, metal);
    mb.box_axes(off(base, 0.0, 1.27 + bob, 0.21 + lean * 0.30), r * 0.06, u * 0.10, f * 0.03, gold);
    mb.box_axes(off(base, 0.0, 1.10 + bob, 0.20 + lean * 0.30), r * 0.24, u * 0.035, f * 0.035, metal_dark);
    // belt, buckle and side pouch
    mb.box_axes(off(base, 0.0, 0.93 + bob, lean * 0.22), r * 0.31, u * 0.055, f * 0.185, leather);
    mb.box_axes(off(base, 0.0, 0.93 + bob, 0.19 + lean * 0.22), r * 0.07, u * 0.06, f * 0.02, gold);
    mb.box_axes(off(base, 0.31, 0.86 + bob, 0.08 + lean * 0.2), r * 0.07, u * 0.10, f * 0.09, leather);
    // layered shoulder pauldrons
    for sx in [-1.0f32, 1.0] {
        mb.ellipsoid(off(base, sx * 0.33, 1.50 + bob, 0.05), V3::new(0.115, 0.085, 0.12), 7, 4, metal, 0.0);
        mb.ellipsoid(off(base, sx * 0.40, 1.42 + bob, 0.05), V3::new(0.085, 0.065, 0.10), 6, 3, metal_dark, 0.0);
    }
    // ---- legs and boots ----
    let (kl, foot_l) = limb(&mut mb, base, r, u, f, -0.16, 0.92 + bob * 0.5, leg_l, 0.125, 0.43, 0.13, pants);
    let (kr, foot_r) = limb(&mut mb, base, r, u, f, 0.16, 0.92 + bob * 0.5, leg_r, 0.125, 0.43, 0.13, pants);
    mb.ellipsoid(kl + f * 0.10, V3::new(0.10, 0.10, 0.075), 6, 3, metal, 0.0);
    mb.ellipsoid(kr + f * 0.10, V3::new(0.10, 0.10, 0.075), 6, 3, metal, 0.0);
    for foot in [foot_l, foot_r] {
        mb.box_axes(foot + u * 0.02 + f * 0.06, r * 0.14, u * 0.11, f * 0.21, boot);
        mb.box_axes(foot + u * 0.12 + f * 0.01, r * 0.145, u * 0.045, f * 0.155, leather);
        mb.box_axes(foot + u * 0.00 + f * 0.20, r * 0.12, u * 0.07, f * 0.09, metal_dark);
    }
    // ---- arms, sleeves, bracers and gloves ----
    let (jl, hand_l) = limb(&mut mb, base, r, u, f, -0.36, 1.47 + bob, arm_l, 0.105, 0.33, 0.115, tunic_dark);
    let (jr, hand_r) = limb(&mut mb, base, r, u, f, 0.36, 1.47 + bob, arm_r, 0.105, 0.33, 0.115, tunic_dark);
    mb.ellipsoid(jl + f * 0.02, V3::new(0.115, 0.09, 0.115), 7, 4, metal, 0.0);
    mb.ellipsoid(jr + f * 0.02, V3::new(0.115, 0.09, 0.115), 7, 4, metal, 0.0);
    mb.box_axes(hand_l + u * 0.05, r * 0.105, u * 0.10, f * 0.105, metal);
    mb.box_axes(hand_r + u * 0.05, r * 0.105, u * 0.10, f * 0.105, metal);
    mb.ellipsoid(hand_l, V3::splat(0.09), 6, 4, leather, 0.0);
    mb.ellipsoid(hand_r, V3::splat(0.09), 6, 4, leather, 0.0);
    // ---- head, hair, circlet and face ----
    let head_c = off(base, 0.0, 1.74 + bob, 0.03 + lean * 0.45);
    mb.ellipsoid(head_c, V3::new(0.19, 0.21, 0.19), 9, 6, skin, 0.0);
    mb.ellipsoid(head_c - u * 0.06 + f * 0.03, V3::new(0.16, 0.13, 0.16), 8, 4, skin, 0.0);
    // hair cap, back hair, side locks and fringe
    mb.ellipsoid(head_c + u * 0.09 - f * 0.03, V3::new(0.205, 0.15, 0.205), 9, 4, hair, 0.0);
    mb.ellipsoid(head_c + u * 0.02 - f * 0.10, V3::new(0.19, 0.17, 0.13), 8, 4, hair, 0.0);
    for sx in [-1.0f32, 1.0] {
        mb.ellipsoid(head_c + r * (sx * 0.17) + u * 0.02 - f * 0.02, V3::new(0.05, 0.13, 0.10), 6, 3, hair, 0.0);
    }
    mb.box_axes(head_c + u * 0.125 + f * 0.145, r * 0.16, u * 0.045, f * 0.05, hair);
    // gold circlet with a gem
    mb.box_axes(head_c + u * 0.082 + f * 0.172, r * 0.165, u * 0.024, f * 0.03, gold);
    mb.box_axes(head_c + u * 0.082 + r * 0.182, f * 0.13, u * 0.024, r * 0.03, gold);
    mb.box_axes(head_c + u * 0.082 - r * 0.182, f * 0.13, u * 0.024, r * 0.03, gold);
    mb.box_axes(head_c + u * 0.082 + f * 0.195, r * 0.032, u * 0.036, f * 0.02, [0.42, 0.85, 1.0, 1.0]);
    // eyes, brows, nose and mouth
    for sx in [-1.0f32, 1.0] {
        mb.box_axes(head_c + r * (sx * 0.072) + f * 0.183 + u * 0.005, r * 0.030, u * 0.032, f * 0.02, [0.12, 0.10, 0.14, 1.0]);
        mb.box_axes(head_c + r * (sx * 0.072) + f * 0.181 + u * 0.060, r * 0.040, u * 0.010, f * 0.02, hair);
    }
    mb.box_axes(head_c + f * 0.19 - u * 0.025, r * 0.022, u * 0.042, f * 0.03, [0.86, 0.70, 0.55, 1.0]);
    mb.box_axes(head_c + f * 0.178 - u * 0.088, r * 0.055, u * 0.014, f * 0.02, [0.62, 0.36, 0.32, 1.0]);
    add_mb(out, mb);
}

fn add_octahedron_glow(_mb: &mut MeshBuilder, _c: V3, _rx: f32, _ry: f32, _rz: f32, _col: [f32; 4]) {
    // Stub: glow accent is cosmetic; keep as no-op to avoid geometry cost.
}

#[allow(dead_code)]
fn _keep_imports(_: Screen) {}

fn build_goblin(out: &mut Vec<WorldVertex>, pos: V3, yaw: f32, kind: u8, flash: f32, anim: f32, windup: f32) {
    let mut mb = MeshBuilder::new();
    let base = V3::new(pos.x, pos.y, pos.z);
    let f = V3::new(yaw.sin(), 0.0, yaw.cos()).norm();
    let r = V3::new(yaw.cos(), 0.0, -yaw.sin());
    let u = V3::UP;
    let brute = kind == 1;
    let shaman = kind == 2;
    let s = if brute { 1.42 } else if shaman { 0.92 } else { 1.0 };
    let phase = anim * 6.4;
    let swing = phase.sin() * 0.42;
    let mut arm_r = -swing + if windup > 0.0 { 2.35 } else { 0.15 };
    let arm_l = swing * 0.7 - 0.15;
    let leg_l = swing;
    let leg_r = -swing;
    let dark_skin = if shaman { rgba(0x6E8B45, 1.0) } else if brute { rgba(0x5A6B4C, 1.0) } else { rgba(0x53643B, 1.0) };
    let armor = if shaman { rgba(0x4A2A6A, 1.0) } else if brute { rgba(0x2A3552, 1.0) } else { rgba(0x4A2436, 1.0) };
    let leather = rgba(0x33231A, 1.0);
    let bone = rgba(0xD9CFA6, 1.0);
    let eye = [1.0, 0.36, 0.22, 1.0];
    let skin = lighten(dark_skin, flash * 0.65);
    let arm = lighten(armor, flash * 0.65);
    let leather = lighten(leather, flash * 0.65);
    let bone = lighten(bone, flash * 0.5);
    let off = |lx: f32, ly: f32, lz: f32| base + r * (lx * s) + u * (ly * s) + f * (lz * s);

    // legs
    let (_, foot_l) = limb(&mut mb, base, r, u, f, -0.17 * s, 0.80 * s, leg_l, 0.135 * s, 0.38 * s, 0.14 * s, leather);
    let (_, foot_r) = limb(&mut mb, base, r, u, f, 0.17 * s, 0.80 * s, leg_r, 0.135 * s, 0.38 * s, 0.14 * s, leather);
    mb.box_axes(foot_l + u * 0.02 * s + f * 0.06 * s, r * (0.15 * s), u * (0.10 * s), f * (0.22 * s), armor);
    mb.box_axes(foot_r + u * 0.02 * s + f * 0.06 * s, r * (0.15 * s), u * (0.10 * s), f * (0.22 * s), armor);
    // belly and chest
    if brute {
        mb.ellipsoid(off(0.0, 1.02, 0.02), V3::new(0.38 * s, 0.35 * s, 0.32 * s), 8, 5, armor, 0.0);
    }
    mb.box_axes(off(0.0, 1.20, 0.03), r * (0.29 * s), u * (0.32 * s), f * (0.20 * s), arm);
    mb.box_axes(off(0.0, 0.90, 0.0), r * (0.31 * s), u * (0.055 * s), f * (0.215 * s), leather);
    if brute {
        mb.ellipsoid(off(-0.43, 1.42, 0.0), V3::splat(0.22 * s), 7, 4, skin, 0.0);
        mb.ellipsoid(off(0.43, 1.42, 0.0), V3::splat(0.22 * s), 7, 4, skin, 0.0);
    }
    // arms
    let (jl, hand_l) = limb(&mut mb, base, r, u, f, -0.35 * s, 1.39 * s, arm_l, 0.105 * s, 0.32 * s, 0.11 * s, arm);
    let (_, hand_r) = limb(&mut mb, base, r, u, f, 0.35 * s, 1.39 * s, arm_r, 0.105 * s, 0.32 * s, 0.11 * s, arm);
    let _ = jl;
    mb.ellipsoid(hand_l, V3::splat(0.10 * s), 5, 3, skin, 0.0);
    mb.ellipsoid(hand_r, V3::splat(0.10 * s), 5, 3, skin, 0.0);
    // head
    let hc = off(0.0, 1.62, 0.10);
    mb.ellipsoid(hc, V3::new(0.215 * s, 0.20 * s, 0.22 * s), 8, 5, skin, 0.0);
    // jaw
    mb.box_axes(off(0.0, 1.53, 0.23), r * (0.15 * s), u * (0.07 * s), f * (0.10 * s), skin);
    // ears / horns
    mb.beam(off(-0.16, 1.70, 0.03), off(-0.32, 1.86, -0.03), 0.045 * s, bone);
    mb.beam(off(0.16, 1.70, 0.03), off(0.32, 1.86, -0.03), 0.045 * s, bone);
    // tusks: bigger on the brute
    let tusk = if brute { 0.30 } else { 0.13 };
    mb.beam(off(-0.10, 1.51, 0.28), off(-0.17, 1.51 + tusk, 0.36 + tusk * 0.4), 0.035 * s, bone);
    mb.beam(off(0.10, 1.51, 0.28), off(0.17, 1.51 + tusk, 0.36 + tusk * 0.4), 0.035 * s, bone);
    // glowing eyes
    mb.box_axes(off(-0.078, 1.65, 0.30), r * (0.028 * s), u * (0.024 * s), f * (0.02 * s), eye);
    mb.box_axes(off(0.078, 1.65, 0.30), r * (0.028 * s), u * (0.024 * s), f * (0.02 * s), eye);
    if shaman {
        // pointed purple hat
        mb.cone(off(0.0, 1.84, 0.08), 0.25 * s, 0.52 * s, 7, rgba(0x6A2A8A, 1.0));
    }
    if shaman {
        // gnarled staff with a purple orb
        let top = hand_r + u * 1.35 * s + f * 0.10 * s;
        mb.beam(hand_r - u * 0.55 * s, top, 0.042 * s, rgba(0x4A3524, 1.0));
        mb.ellipsoid(top + u * 0.10 * s, V3::splat(0.13 * s), 6, 4, rgba(0x8E58D8, 1.0), 0.0);
    } else {
        // club or cleaver in the right hand
        let club_dir = if windup > 0.0 {
            (u * 0.85 - f * 0.35 + r * 0.25).norm()
        } else {
            (u * 0.35 + f * 0.85 + r * 0.25).norm()
        };
        let c0 = hand_r - club_dir * (0.25 * s);
        let c1 = hand_r + club_dir * (if brute { 1.05 } else { 0.85 } * s);
        mb.beam(c0, c1, (if brute { 0.075 } else { 0.05 }) * s, leather);
        if brute {
            mb.ellipsoid(c1, V3::new(0.23 * s, 0.27 * s, 0.23 * s), 7, 4, rgba(0x57525C, 1.0), 0.0);
            mb.beam(c1 - u * 0.16 * s, c1 + u * 0.16 * s, 0.05 * s, rgba(0x8E8896, 1.0));
        } else {
            mb.box_axes(c1, r * (0.18 * s), club_dir * (0.22 * s), club_dir.cross(r).norm() * (0.05 * s), rgba(0x8D8B92, 1.0));
        }
    }
    add_mb(out, mb);
}

fn build_wisp(out: &mut Vec<WorldVertex>, pos: V3, phase: f32, flash: f32, aggro: bool) {
    let mut mb = MeshBuilder::new();
    let c = pos;
    let core = lighten(rgba(0x2A1550, 1.0), flash * 0.7);
    mb.ellipsoid(c, V3::new(0.46, 0.46, 0.46), 10, 6, core, 0.0);
    mb.ellipsoid(c, V3::new(0.28, 0.28, 0.28), 8, 5, lighten(rgba(0x8E58D8, 1.0), flash * 0.5), 0.0);
    // eyes
    let f = V3::new(phase.cos() * 0.35, 0.0, phase.sin() * 0.35);
    let ec = c + f + V3::new(0.0, 0.05, 0.0);
    let right = V3::new(1.0, 0.0, 0.0);
    mb.box_axes(ec - right * 0.11 + V3::new(0.0, 0.0, 0.3), right * 0.045, V3::UP * 0.035, V3::new(0.0, 0.0, 0.035), [1.0, 0.42, 0.3, 1.0]);
    mb.box_axes(ec + right * 0.11 + V3::new(0.0, 0.0, 0.3), right * 0.045, V3::UP * 0.035, V3::new(0.0, 0.0, 0.035), [1.0, 0.42, 0.3, 1.0]);
    add_mb(out, mb);
    // orbiting shards
    for k in 0..3 {
        let a = phase * (if aggro { 2.4 } else { 1.2 }) + k as f32 * 2.094;
        let p = c + V3::new(a.cos() * 0.80, (a * 1.3).sin() * 0.30, a.sin() * 0.80);
        add_octahedron(out, p, 0.12, 0.18, 0.12, [0.72, 0.48, 1.0, 0.95]);
    }
}

fn build_npc(out: &mut Vec<WorldVertex>, pos: V3, yaw: f32, time: f32, marker: bool) {
    let mut mb = MeshBuilder::new();
    let base = pos;
    let f = V3::new(yaw.sin(), 0.0, yaw.cos());
    let r = V3::new(yaw.cos(), 0.0, -yaw.sin());
    let u = V3::UP;
    let robe = rgba(0x443575, 1.0);
    let robe_dark = rgba(0x2C2352, 1.0);
    let trim = rgba(0xE4B95A, 1.0);
    let skin = rgba(0xE3B58B, 1.0);
    let beard = rgba(0xECE8E0, 1.0);
    mb.cone(base, 0.44, 1.18, 9, robe);
    mb.ellipsoid(base + u * 1.22, V3::new(0.31, 0.36, 0.24), 8, 5, robe_dark, 0.0);
    mb.box_axes(base + u * 1.00 + f * 0.02, r * 0.40, u * 0.055, f * 0.27, trim);
    // arms folded in front
    mb.beam(base + r * 0.30 + u * 1.36, base + f * 0.24 + r * 0.08 + u * 1.18, 0.10, robe_dark);
    mb.beam(base - r * 0.30 + u * 1.36, base + f * 0.24 - r * 0.08 + u * 1.18, 0.10, robe_dark);
    // head, hood, beard
    let hc = base + u * 1.76 + f * 0.03;
    mb.ellipsoid(hc, V3::new(0.185, 0.21, 0.19), 8, 5, skin, 0.0);
    mb.ellipsoid(hc + u * 0.11 - f * 0.05, V3::new(0.235, 0.17, 0.23), 8, 4, robe, 0.0);
    mb.ellipsoid(hc + u * -0.20 + f * 0.10, V3::new(0.15, 0.25, 0.12), 7, 4, beard, 0.0);
    mb.box_axes(hc - r * 0.07 + f * 0.18 + u * 0.02, r * 0.025, u * 0.022, f * 0.018, [0.12, 0.10, 0.14, 1.0]);
    mb.box_axes(hc + r * 0.07 + f * 0.18 + u * 0.02, r * 0.025, u * 0.022, f * 0.018, [0.12, 0.10, 0.14, 1.0]);
    // staff
    let sp = base + r * 0.46 + f * 0.18;
    let stop = sp + u * 2.2 + r * 0.05;
    mb.beam(sp, stop, 0.042, rgba(0x5B3E28, 1.0));
    add_mb(out, mb);
    add_octahedron(out, stop + u * 0.16, 0.12, 0.22, 0.12, [1.0, 0.86, 0.48, 1.0]);
    if marker {
        let p = base + u * (2.55 + (time * 2.2).sin() * 0.10) + r * 0.0;
        add_octahedron(out, p, 0.15, 0.30, 0.15, [1.0, 0.82, 0.30, 1.0]);
        add_octahedron(out, p, 0.065, 0.14, 0.065, [1.0, 1.0, 0.86, 1.0]);
    }
}

/// Wild mobs from the HTML SPECIES registry, built from simple low-poly parts per body plan.
fn build_mob(out: &mut Vec<WorldVertex>, m: &mobs::Mob, flash: f32, scale: f32) {
    let sp = m.sp();
    let mut mb = MeshBuilder::new();
    let base = m.pos;
    let f = V3::new(m.yaw.sin(), 0.0, m.yaw.cos());
    let r = V3::new(m.yaw.cos(), 0.0, -m.yaw.sin());
    let u = V3::UP;
    let c1 = lighten([sp.c1[0], sp.c1[1], sp.c1[2], 1.0], flash * 0.6);
    let c2 = lighten([sp.c2[0], sp.c2[1], sp.c2[2], 1.0], flash * 0.6);
    let dk = lighten([sp.c1[0] * 0.55, sp.c1[1] * 0.55, sp.c1[2] * 0.55, 1.0], flash * 0.4);
    let eye = [0.03, 0.03, 0.03, 1.0];
    let sc = scale;
    let ph = m.phase;
    let off = |lx: f32, ly: f32, lz: f32| base + r * (lx * sc) + u * (ly * sc) + f * (lz * sc);
    let ell = |mb: &mut MeshBuilder, lx: f32, ly: f32, lz: f32, rx: f32, ry: f32, rz: f32, col: [f32; 4]| {
        mb.ellipsoid(off(lx, ly, lz), V3::new(rx * sc, ry * sc, rz * sc), 7, 4, col, m.yaw);
    };
    match sp.plan {
        "quad" => {
            let l = if sp.long { 1.15 } else { 1.0 };
            let fat = if sp.fat { 1.25 } else { 1.0 };
            ell(&mut mb, 0.0, 0.72 * l, 0.0, 0.41 * fat, 0.39 * fat, 0.75 * l * if sp.lizard { 1.2 } else { 1.0 }, c1);
            if sp.fluff {
                for i in 0..7 {
                    let a = i as f32 * 0.9;
                    ell(&mut mb, a.cos() * 0.3, 0.8 + (i as f32 * 2.0).sin() * 0.12, (i as f32 * 1.7).sin() * 0.5, 0.24, 0.24, 0.24, lighten(c1, 0.06));
                }
            }
            ell(&mut mb, 0.0, 0.96 * l, 0.8, 0.25, 0.26, 0.30, c1);
            ell(&mut mb, 0.0, 0.88 * l, 1.1, 0.13, 0.12, 0.19, c2);
            if !sp.lizard {
                ell(&mut mb, 0.0, 0.96 * l, 1.24, 0.07, 0.07, 0.07, dk);
            }
            ell(&mut mb, 0.13, 1.03 * l, 0.98, 0.045, 0.045, 0.045, eye);
            ell(&mut mb, -0.13, 1.03 * l, 0.98, 0.045, 0.045, 0.045, eye);
            if sp.ears > 0 {
                let h = if sp.ears == 2 { 0.42 } else { 0.24 };
                for sx in [-1.0f32, 1.0] {
                    mb.beam(off(sx * 0.14, 1.12 * l, 0.72), off(sx * (0.14 + h * 0.25), 1.2 * l + h, 0.72), 0.075 * sc, c1);
                }
            }
            match sp.horn {
                1 => {
                    for sx in [-1.0f32, 1.0] {
                        mb.beam(off(sx * 0.1, 1.2 * l, 0.72), off(sx * 0.3, 1.55 * l, 0.72), 0.045 * sc, c2);
                        mb.beam(off(sx * 0.3, 1.55 * l, 0.72), off(sx * 0.1, 1.82 * l, 0.72), 0.035 * sc, c2);
                    }
                }
                4 => {
                    mb.beam(off(0.0, 1.15 * l, 1.05), off(0.0, 1.5 * l, 1.35), 0.10 * sc, c2);
                }
                2 | 3 | 5 => {
                    for sx in [-1.0f32, 1.0] {
                        mb.beam(off(sx * 0.12, 1.2 * l, 0.75), off(sx * 0.3, 1.68 * l, 0.75), 0.06 * sc, c2);
                    }
                }
                _ => {}
            }
            if sp.tusk {
                for sx in [-1.0f32, 1.0] {
                    mb.beam(off(sx * 0.1, 0.84 * l, 1.1), off(sx * 0.16, 1.06 * l, 1.3), 0.035 * sc, c2);
                }
            }
            for (lx, lz) in [(-0.28f32, 0.5f32), (0.28, 0.5), (-0.28, -0.5), (0.28, -0.5)] {
                let gait = if m.alive && m.st != mobs::ST_WANDER { (ph * 8.0 + lx * 4.0).sin() * 0.08 } else { 0.0 };
                mb.beam(off(lx, 0.5 * l, lz), off(lx + gait, 0.02, lz + gait * 0.5), 0.085 * sc, dk);
            }
            if sp.tail > 0.0 {
                let tl = sp.tail;
                mb.beam(off(0.0, 0.72 * l, -0.62), off(0.0, 0.72 * l + if sp.lizard { 0.08 } else { 0.3 * tl }, -0.68 - tl * 0.8), 0.10 * sc, if sp.lizard { c1 } else { c2 });
            }
        }
        "bird" => {
            let big = if sp.long { 1.3 } else { 1.0 };
            let flap = if m.alive { (ph * 6.0).sin() * 0.28 } else { 0.0 };
            ell(&mut mb, 0.0, 0.0, 0.0, 0.20, 0.16, 0.30, c1);
            ell(&mut mb, 0.0, 0.12, 0.32, 0.12, 0.12, 0.12, c1);
            if sp.owl {
                ell(&mut mb, 0.0, 0.14, 0.30, 0.14, 0.14, 0.14, c1);
                for sx in [-1.0f32, 1.0] {
                    ell(&mut mb, sx * 0.07, 0.17, 0.42, 0.06, 0.06, 0.04, [1.0, 0.8, 0.1, 1.0]);
                }
                mb.beam(off(0.0, 0.10, 0.45), off(0.0, 0.03, 0.56), 0.03 * sc, dk);
            } else {
                let bl = if sp.beak { 0.24 } else { 0.14 };
                mb.beam(off(0.0, 0.12, 0.44), off(0.0, 0.08, 0.44 + bl), 0.035 * sc, [1.0, 0.7, 0.2, 1.0]);
            }
            if sp.long {
                mb.beam(off(0.0, -0.05, 0.22), off(0.0, -0.35, 0.42), 0.035 * sc, c1);
                mb.beam(off(0.06, -0.4, 0.1), off(0.06, -0.05, 0.36), 0.02 * sc, dk);
                mb.beam(off(-0.06, -0.4, 0.1), off(-0.06, -0.05, 0.36), 0.02 * sc, dk);
            }
            for sx in [-1.0f32, 1.0] {
                mb.box_axes(off(sx * 0.55 * big, 0.02 + flap * 0.5, -0.02), r * (0.52 * big * sc), u * (0.04 * sc), f * (0.25 * sc), c1);
            }
            ell(&mut mb, 0.0, 0.0, -0.36, 0.12, 0.05, 0.20, c2);
        }
        "bat" => {
            let flap = (ph * 9.0).sin() * 0.25;
            ell(&mut mb, 0.0, 0.0, 0.0, 0.15, 0.14, 0.20, c1);
            ell(&mut mb, 0.0, 0.06, 0.20, 0.10, 0.10, 0.10, c1);
            for sx in [-1.0f32, 1.0] {
                mb.beam(off(sx * 0.06, 0.14, 0.22), off(sx * 0.12, 0.30, 0.20), 0.035 * sc, c1);
                ell(&mut mb, sx * 0.04, 0.08, 0.30, 0.025, 0.025, 0.025, [1.0, 0.2, 0.2, 1.0]);
                mb.box_axes(off(sx * 0.55, 0.1 + flap, -0.05), r * (0.46 * sc), u * (0.045 * sc), f * (0.26 * sc), c1);
            }
        }
        "butterfly" => {
            let flap = (ph * 14.0).sin() * 0.45;
            mb.beam(off(0.0, 0.0, 0.18), off(0.0, 0.0, -0.22), 0.03 * sc, [0.1, 0.08, 0.06, 1.0]);
            for sx in [-1.0f32, 1.0] {
                let wy = flap.abs() * 0.3;
                mb.box_axes(off(sx * 0.34, wy, 0.08), r * (0.34 * sc), u * (0.03 * sc), f * (0.18 * sc), c1);
                mb.box_axes(off(sx * 0.22, wy, -0.22), r * (0.22 * sc), u * (0.03 * sc), f * (0.17 * sc), c2);
            }
        }
        "dragonfly" => {
            let flap = (ph * 18.0).sin() * 0.5;
            mb.beam(off(0.0, 0.0, 0.55), off(0.0, 0.0, -0.75), 0.035 * sc, c1);
            ell(&mut mb, 0.0, 0.0, 0.60, 0.07, 0.07, 0.08, c2);
            for sx in [-1.0f32, 1.0] {
                for z in [0.10f32, -0.12] {
                    mb.box_axes(off(sx * 0.36, flap * 0.2, z), r * (0.34 * sc), u * (0.025 * sc), f * (0.09 * sc), c2);
                }
            }
        }
        "wisp" => {
            ell(&mut mb, 0.0, 0.0, 0.0, 0.14, 0.14, 0.14, c1);
            ell(&mut mb, 0.0, 0.0, 0.0, 0.24, 0.24, 0.24, [sp.c1[0], sp.c1[1], sp.c1[2], 0.45]);
            for sx in [-1.0f32, 1.0] {
                mb.box_axes(off(sx * 0.2, 0.06, 0.0), r * (0.16 * sc), u * (0.025 * sc), f * (0.05 * sc), c2);
            }
        }
        "whale" => {
            ell(&mut mb, 0.0, 0.0, 0.0, 0.43, 0.40, 1.10, c1);
            ell(&mut mb, 0.0, -0.12, 0.70, 0.42, 0.20, 0.45, c2);
            ell(&mut mb, 0.24, 0.12, 0.85, 0.05, 0.05, 0.05, eye);
            ell(&mut mb, -0.24, 0.12, 0.85, 0.05, 0.05, 0.05, eye);
            for sx in [-1.0f32, 1.0] {
                mb.beam(off(sx * 0.4, -0.2, 0.15), off(sx * 1.30, -0.2, 0.0), 0.11 * sc, c1);
                mb.box_axes(off(sx * 0.62, 0.12, -0.9), r * (0.50 * sc), u * (0.035 * sc), f * (0.45 * sc), c2);
            }
            mb.box_axes(off(0.0, 0.35, -1.25), r * (0.035 * sc), u * (0.55 * sc), f * (0.45 * sc), c1);
            for i in 0..4 {
                let z = 0.3 - i as f32 * 0.35;
                mb.beam(off(0.0, 0.38, z), off(0.0, 0.68, z - 0.05), 0.04 * sc, c2);
            }
        }
        "wyvern" => {
            let flap = (ph * 6.0).sin() * 0.35;
            ell(&mut mb, 0.0, 0.0, 0.0, 0.255, 0.24, 0.48, c1);
            ell(&mut mb, 0.0, 0.10, 0.52, 0.17, 0.17, 0.17, c1);
            mb.beam(off(0.0, 0.04, 0.68), off(0.0, 0.0, 0.98), 0.09 * sc, c2);
            for sx in [-1.0f32, 1.0] {
                mb.beam(off(sx * 0.10, 0.20, 0.50), off(sx * 0.18, 0.48, 0.42), 0.035 * sc, c2);
                ell(&mut mb, sx * 0.08, 0.14, 0.65, 0.035, 0.035, 0.035, [1.0, 0.9, 0.2, 1.0]);
                mb.box_axes(off(sx * 0.85, 0.22 + flap, -0.10), r * (0.62 * sc), u * (0.06 * sc), f * (0.36 * sc), c1);
                mb.box_axes(off(sx * 0.62, 0.30 + flap * 1.5, -0.20), r * (0.34 * sc), u * (0.045 * sc), f * (0.20 * sc), c2);
            }
            mb.beam(off(0.0, 0.0, -0.45), off(0.0, 0.04, -1.40), 0.11 * sc, c1);
            mb.beam(off(0.0, 0.04, -1.40), off(0.0, 0.04, -1.62), 0.06 * sc, c2);
        }
        "ray" => {
            let flap = (ph * 3.0).sin() * 0.18;
            ell(&mut mb, 0.0, 0.0, 0.0, 0.30, 0.09, 0.36, c1);
            for sx in [-1.0f32, 1.0] {
                mb.box_axes(off(sx * 0.78, flap * sx, -0.08), r * (0.50 * sc), u * (0.035 * sc), f * (0.42 * sc), c1);
                ell(&mut mb, sx * 0.12, 0.08, 0.40, 0.04, 0.04, 0.04, eye);
            }
            mb.beam(off(0.0, -0.02, -0.30), off(0.0, -0.02, -1.50), 0.03 * sc, dk);
        }
        "jelly" => {
            let k = if sp.squid { 0.7 } else { 1.0 };
            ell(&mut mb, 0.0, 0.20, 0.0, 0.48 * k, if sp.squid { 0.65 } else { 0.40 }, 0.48 * k, c1);
            ell(&mut mb, 0.0, 0.25, 0.0, 0.36 * k, if sp.squid { 0.55 } else { 0.30 }, 0.36 * k, c2);
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let len = if sp.squid { 0.9 } else { 1.0 + (i % 2) as f32 * 0.5 };
                let wob = (ph * 2.0 + i as f32).sin() * 0.12;
                let top = off(a.cos() * 0.25, 0.0, a.sin() * 0.25);
                let by = if sp.squid { -0.7 } else { -0.9 - (i % 2) as f32 * 0.4 } - len * 0.2;
                let bot = off(a.cos() * (0.25 + wob), by, a.sin() * (0.25 + wob));
                mb.beam(top, bot, 0.03 * sc, c2);
            }
        }
        "fish" => {
            let l = if sp.long { 1.4 } else { 1.0 };
            let wag = (ph * 8.0).sin() * 0.15;
            ell(&mut mb, 0.0, 0.0, 0.0, 0.16, 0.19, 0.48 * l, c1);
            ell(&mut mb, 0.0, -0.03, -0.10 * l, 0.11, 0.13, 0.42 * l, c2);
            mb.box_axes(off(wag, 0.0, -0.62 * l), r * (0.03 * sc), u * (0.22 * sc), f * (0.18 * sc), c1);
            mb.box_axes(off(0.0, 0.24, -0.05 * l), r * (0.025 * sc), u * (0.14 * sc), f * (0.16 * l * sc), c2);
            ell(&mut mb, 0.11, 0.05, 0.34 * l, 0.04, 0.04, 0.04, eye);
            ell(&mut mb, -0.11, 0.05, 0.34 * l, 0.04, 0.04, 0.04, eye);
            for sx in [-1.0f32, 1.0] {
                mb.beam(off(sx * 0.10, -0.12, 0.10), off(sx * 0.32, -0.24, -0.12), 0.03 * sc, c2);
            }
        }
        "snake" => {
            let n = 9;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let r0 = 0.09 * (1.0 - t * 0.6) + 0.03;
                let wig = (ph * 5.0 + t * 5.0).sin() * 0.22 * t.max(0.1);
                ell(&mut mb, wig, 0.08 + t * 0.06, 0.8 - t * 1.6, r0 * 1.2, r0, r0 * 1.2, if i % 2 == 0 { c1 } else { c2 });
            }
            ell(&mut mb, 0.0, 0.10, 0.86, 0.10, 0.08, 0.11, c1);
            ell(&mut mb, 0.05, 0.14, 0.93, 0.025, 0.025, 0.025, [1.0, 0.9, 0.0, 1.0]);
            ell(&mut mb, -0.05, 0.14, 0.93, 0.025, 0.025, 0.025, [1.0, 0.9, 0.0, 1.0]);
        }
        "turtle" => {
            ell(&mut mb, 0.0, 0.32, 0.0, 0.42, 0.27, 0.50, c1);
            ell(&mut mb, 0.0, 0.42, 0.0, 0.34, 0.16, 0.40, c2);
            ell(&mut mb, 0.0, 0.25, 0.55, 0.14, 0.12, 0.15, c2);
            for (lx, lz) in [(-0.3f32, 0.3f32), (0.3, 0.3), (-0.3, -0.3), (0.3, -0.3)] {
                let paddle = if m.alive && sp.swim { (ph * 3.0 + lx * 3.0).sin() * 0.12 } else { 0.0 };
                ell(&mut mb, lx, 0.10, lz + paddle, 0.12, 0.07, 0.18, c2);
            }
        }
        "frog" => {
            ell(&mut mb, 0.0, 0.28, 0.0, 0.30, 0.22, 0.33, c1);
            for sx in [-1.0f32, 1.0] {
                ell(&mut mb, sx * 0.14, 0.50, 0.20, 0.10, 0.10, 0.10, c2);
                ell(&mut mb, sx * 0.14, 0.53, 0.27, 0.04, 0.04, 0.04, eye);
                ell(&mut mb, sx * 0.30, 0.10, -0.20, 0.10, 0.08, 0.18, c1);
                ell(&mut mb, sx * 0.22, 0.06, 0.30, 0.06, 0.05, 0.09, c1);
            }
        }
        "slime" => {
            let sq = if m.alive { (ph * 4.0).sin() * 0.12 } else { 0.0 };
            ell(&mut mb, 0.0, 0.35, 0.0, 0.50, 0.36 * (1.0 + sq), 0.50 * (1.0 - sq * 0.5), c1);
            ell(&mut mb, 0.0, 0.38, 0.0, 0.36, 0.25, 0.36, c2);
            ell(&mut mb, 0.16, 0.50, 0.34, 0.06, 0.07, 0.05, eye);
            ell(&mut mb, -0.16, 0.50, 0.34, 0.06, 0.07, 0.05, eye);
        }
        "beetle" => {
            ell(&mut mb, 0.0, 0.34, 0.0, 0.36, 0.26, 0.50, c1);
            ell(&mut mb, 0.0, 0.48, -0.05, 0.32, 0.18, 0.44, c2);
            ell(&mut mb, 0.0, 0.30, 0.52, 0.20, 0.16, 0.16, dk);
            for sx in [-1.0f32, 1.0] {
                for (k, lz) in [0.30f32, 0.0, -0.30].iter().enumerate() {
                    let w = (ph * 10.0 + k as f32 * 2.0).sin() * 0.06;
                    mb.beam(off(sx * 0.30, 0.20, *lz), off(sx * (0.58 + w), 0.0, *lz + w), 0.035 * sc, dk);
                }
            }
        }
        "scorpion" => {
            ell(&mut mb, 0.0, 0.30, 0.0, 0.30, 0.20, 0.48, c1);
            let mut prev = off(0.0, 0.34, -0.42);
            for i in 1..6 {
                let a = i as f32 / 5.0 * std::f32::consts::PI * 0.85;
                let p = off((ph * 3.0 + i as f32).sin() * 0.05, 0.34 + a.sin() * 0.75, -0.42 - a.cos() * 0.55 + a.sin() * 0.2);
                mb.beam(prev, p, 0.07 * sc, if i % 2 == 0 { c1 } else { c2 });
                prev = p;
            }
            let st = off(0.0, 0.95, -0.30);
            mb.beam(prev, st + f * 0.25, 0.05 * sc, c2);
            for sx in [-1.0f32, 1.0] {
                mb.beam(off(sx * 0.20, 0.26, 0.38), off(sx * 0.42, 0.22, 0.66), 0.08 * sc, c1);
                mb.beam(off(sx * 0.42, 0.22, 0.66), off(sx * 0.30, 0.20, 0.92), 0.06 * sc, c2);
                for (k, lz) in [0.25f32, 0.0, -0.25].iter().enumerate() {
                    let w = (ph * 8.0 + k as f32 * 2.0).sin() * 0.05;
                    mb.beam(off(sx * 0.25, 0.20, *lz), off(sx * (0.52 + w), 0.0, *lz + w), 0.03 * sc, dk);
                }
            }
        }
        "crab" => {
            ell(&mut mb, 0.0, 0.26, 0.0, 0.42, 0.20, 0.36, c1);
            for sx in [-1.0f32, 1.0] {
                mb.beam(off(sx * 0.12, 0.40, 0.18), off(sx * 0.14, 0.54, 0.20), 0.03 * sc, c1);
                ell(&mut mb, sx * 0.14, 0.56, 0.21, 0.05, 0.05, 0.05, eye);
                mb.beam(off(sx * 0.36, 0.24, 0.22), off(sx * 0.60, 0.28, 0.46), 0.05 * sc, c1);
                ell(&mut mb, sx * 0.62, 0.30, 0.54, 0.14, 0.09, 0.16, c2);
                for (k, lz) in [0.15f32, -0.05, -0.25].iter().enumerate() {
                    let w = (ph * 9.0 + k as f32 * 1.7).sin() * 0.05;
                    mb.beam(off(sx * 0.36, 0.18, *lz), off(sx * (0.62 + w), 0.02, *lz + w), 0.03 * sc, dk);
                }
            }
        }
        _ => {
            ell(&mut mb, 0.0, 0.35, 0.0, 0.4, 0.35, 0.4, c1);
        }
    }
    add_mb(out, mb);
}

// ---------------------------------------------------------------------------
// Colossi: Stone Titan, Spirit Stag and Sky Leviathan
// ---------------------------------------------------------------------------

fn ry(p: V3, yaw: f32) -> V3 {
    let (s, c) = yaw.sin_cos();
    V3::new(p.x * c + p.z * s, p.y, -p.x * s + p.z * c)
}

fn rx(p: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    V3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

fn build_titan(mb: &mut MeshBuilder, c: &colossi::Colossus, time: f32) {
    let yaw = c.yaw;
    let base = c.pos;
    let ph = c.phase;
    let s = ph.sin();
    let cs = ph.cos();
    let k = c.speed_k;
    let greet = c.greet_t > 0.0;
    let arm_rot = [
        s * 0.4 * k - 0.1,
        if greet { -2.6 + (time * 4.0).sin() * 0.15 } else { -s * 0.4 * k - 0.1 },
    ];
    let fore_rot = [
        -0.5 - s.max(0.0) * 0.3,
        if greet { -0.4 } else { -0.5 - (-s).max(0.0) * 0.3 },
    ];
    let leg_rot = [-s * 0.5 * k, s * 0.5 * k];
    let shin_rot = [(-cs).max(0.0) * 0.7 * k, cs.max(0.0) * 0.7 * k];
    let hips_y = 2.6 - s.abs() * 0.18 * k;
    let torso_yaw = cs * 0.06 * k;
    let torso_pitch = 0.05 * k;
    let head_yaw = if greet { 0.0 } else { (time * 0.3).sin() * 0.3 };
    let wt = |p: V3| base + ry(p * 7.0, yaw);
    let stone = [0.46, 0.43, 0.40, 1.0];
    let stone_d = [0.38, 0.35, 0.33, 1.0];
    let stone_l = [0.50, 0.47, 0.43, 1.0];
    let moss = [0.22, 0.42, 0.14, 1.0];
    let leaf = [0.20, 0.50, 0.15, 1.0];
    let wood = [0.34, 0.24, 0.14, 1.0];
    let glow = [0.5, 1.0, 0.85, 1.0];
    let ell = |mb: &mut MeshBuilder, p: V3, r: V3, col: [f32; 4]| {
        mb.ellipsoid(wt(p), r * 7.0, 6, 4, col, yaw);
    };
    let beam = |mb: &mut MeshBuilder, a: V3, b: V3, rad: f32, col: [f32; 4]| {
        mb.beam(wt(a), wt(b), rad * 7.0, col);
    };
    let hips_pt = |p: V3| V3::new(0.0, hips_y, 0.0) + p;
    let torso_pt = move |p: V3| V3::new(0.0, hips_y, 0.0) + rx(ry(p, torso_yaw), torso_pitch);

    // Hips.
    ell(mb, hips_pt(V3::new(0.0, 0.0, 0.0)), V3::new(0.95 * 1.4, 0.95 * 0.7, 0.95), stone);
    ell(mb, hips_pt(V3::new(-0.9, -0.1, 0.1)), V3::new(0.6, 0.6, 0.6), stone_d);
    ell(mb, hips_pt(V3::new(0.9, -0.1, -0.1)), V3::new(0.6, 0.6, 0.6), stone_d);

    // Torso and moss.
    ell(mb, torso_pt(V3::new(0.0, 1.3, 0.0)), V3::new(1.5 * 1.2, 1.5 * 0.95, 1.5), stone);
    ell(mb, torso_pt(V3::new(0.0, 2.5, 0.1)), V3::new(1.1 * 1.05, 1.1 * 1.05, 1.1 * 1.05), stone_l);
    ell(mb, torso_pt(V3::new(0.0, 0.4, 0.5)), V3::new(0.8 * 0.9, 0.8 * 0.9, 0.8 * 0.9), stone_d);
    for i in 0..9 {
        let h1 = world::hash2(i, 1, 701);
        let h2 = world::hash2(i, 2, 701);
        let h3 = world::hash2(i, 3, 701);
        let h4 = world::hash2(i, 4, 701);
        let rr = 0.3 + h1 * 0.35;
        ell(
            mb,
            torso_pt(V3::new((h2 - 0.5) * 2.4, 3.4 + h3 * 0.5, (h4 - 0.5) * 1.4)),
            V3::new(rr, rr, rr),
            moss,
        );
    }
    // Two small trees grow on the shoulders.
    beam(mb, torso_pt(V3::new(-0.7, 3.4, -0.4)), torso_pt(V3::new(-0.7, 4.0, -0.4)), 0.12, wood);
    ell(mb, torso_pt(V3::new(-0.7, 4.4, -0.4)), V3::new(0.8, 0.8, 0.8), leaf);
    beam(mb, torso_pt(V3::new(0.9, 3.3, -0.5)), torso_pt(V3::new(0.9, 3.8, -0.5)), 0.10, wood);
    ell(mb, torso_pt(V3::new(0.9, 4.0, -0.5)), V3::new(0.6, 0.6, 0.6), leaf);
    // Glowing chest runes.
    ell(mb, torso_pt(V3::new(0.0, 1.6, 1.0)), V3::new(0.32, 0.45, 0.16), glow);
    beam(mb, torso_pt(V3::new(0.5, 1.0, 0.95)), torso_pt(V3::new(0.72, 1.55, 0.85)), 0.045, glow);
    beam(mb, torso_pt(V3::new(-0.5, 1.35, 0.95)), torso_pt(V3::new(-0.78, 1.85, 0.85)), 0.045, glow);

    // Head.
    let head_pt = move |p: V3| torso_pt(V3::new(0.0, 3.7, 0.35) + ry(p, head_yaw));
    ell(mb, head_pt(V3::new(0.0, 0.0, 0.0)), V3::new(0.72 * 1.1, 0.72 * 1.1 * 0.85, 0.72 * 1.1), stone_l);
    ell(mb, head_pt(V3::new(0.0, -0.45, 0.35)), V3::new(0.62, 0.34, 0.5), stone_d);
    ell(mb, head_pt(V3::new(0.0, 0.75, -0.1)), V3::new(0.3, 0.3, 0.3), moss);
    ell(mb, head_pt(V3::new(0.27, 0.04, 0.62)), V3::new(0.11, 0.11, 0.11), glow);
    ell(mb, head_pt(V3::new(-0.27, 0.04, 0.62)), V3::new(0.11, 0.11, 0.11), glow);

    // Arms.
    for (i, sx) in [-1.0f32, 1.0].iter().enumerate() {
        let sx = *sx;
        let sh_p = torso_pt(V3::new(sx * 2.2, 2.9, 0.0));
        let el_p = sh_p + rx(V3::new(0.0, -2.2, 0.0), arm_rot[i]);
        let sh_pt = move |p: V3| sh_p + rx(p, arm_rot[i]);
        let el_pt = move |p: V3| el_p + rx(p, fore_rot[i]);
        ell(mb, sh_pt(V3::new(0.0, 0.1, 0.0)), V3::new(0.9, 0.9, 0.9), stone);
        for j in 0..3 {
            let yy = -0.5 - j as f32 * 1.2;
            ell(mb, sh_pt(V3::new(0.0, yy, 0.0)), V3::new(0.62 * 0.95, 0.62 * 0.85, 0.62), if j % 2 == 0 { stone } else { stone_d });
        }
        for j in 0..3 {
            ell(mb, el_pt(V3::new(0.0, -j as f32 * 1.1, 0.0)), V3::new(0.65 * 0.95, 0.65 * 0.85, 0.65), stone);
        }
        ell(mb, el_pt(V3::new(0.0, -2.4, 0.1)), V3::new(0.95 * 1.1, 0.95, 0.95), stone_l);
    }

    // Legs.
    for (i, sx) in [-1.0f32, 1.0].iter().enumerate() {
        let sx = *sx;
        let hp_p = hips_pt(V3::new(sx * 0.8, -0.2, 0.0));
        let kn_p = hp_p + rx(V3::new(0.0, -2.3, 0.0), leg_rot[i]);
        let hp_pt = move |p: V3| hp_p + rx(p, leg_rot[i]);
        let kn_pt = move |p: V3| kn_p + rx(p, shin_rot[i]);
        for j in 0..3 {
            ell(mb, hp_pt(V3::new(0.0, -j as f32 * 1.0, 0.0)), V3::new(0.75 * 0.95, 0.75 * 0.85, 0.75), stone);
        }
        for j in 0..3 {
            ell(mb, kn_pt(V3::new(0.0, -j as f32 * 0.95, 0.0)), V3::new(0.7 * 0.95, 0.7 * 0.85, 0.7), stone_d);
        }
        ell(mb, kn_pt(V3::new(0.0, -2.3, 0.45)), V3::new(0.9 * 1.1, 0.9 * 0.6, 0.9 * 1.5), stone_l);
        ell(mb, kn_pt(V3::new(0.0, -0.3, 0.4)), V3::new(0.35, 0.35, 0.35), moss);
    }
}

fn build_stag(mb: &mut MeshBuilder, c: &colossi::Colossus, time: f32) {
    let yaw = c.yaw;
    let base = c.pos;
    let ph = c.phase;
    let s = ph.sin();
    let k = c.speed_k;
    let body_y = 2.3 + s.abs() * 0.05 * k;
    let body = [0.92, 0.96, 1.0, 1.0];
    let body_d = [0.84, 0.90, 0.96, 1.0];
    let glow = [0.55, 1.0, 0.95, 1.0];
    let dark = [0.1, 0.1, 0.12, 1.0];
    let eye = [0.05, 0.15, 0.2, 1.0];
    let glow_eye = [0.6, 1.0, 0.95, 1.0];
    let wt = |p: V3| base + ry(p * 3.4, yaw);
    let ell = |mb: &mut MeshBuilder, p: V3, r: V3, col: [f32; 4]| {
        mb.ellipsoid(wt(p), r * 3.4, 7, 5, col, yaw);
    };
    let beam = |mb: &mut MeshBuilder, a: V3, b: V3, rad: f32, col: [f32; 4]| {
        mb.beam(wt(a), wt(b), rad * 3.4, col);
    };
    let bpt = move |p: V3| V3::new(0.0, body_y, 0.0) + p;

    // Body with glowing spots.
    ell(mb, bpt(V3::new(0.0, 0.0, 0.0)), V3::new(0.7 * 0.7, 0.7 * 0.62, 0.7 * 1.35), body);
    ell(mb, bpt(V3::new(0.0, 0.1, 0.8)), V3::new(0.5 * 0.8, 0.5 * 0.9, 0.5), body);
    ell(mb, bpt(V3::new(0.0, 0.2, -0.9)), V3::new(0.38 * 0.95, 0.38 * 0.95, 0.38 * 0.95), body_d);
    beam(mb, bpt(V3::new(0.0, 0.3, -1.05)), bpt(V3::new(0.0, 0.55, -1.62)), 0.11, body);
    for i in 0..7 {
        ell(mb, bpt(V3::new((i % 2) as f32 - 0.5, 0.25 + (i % 3) as f32 * 0.1, -0.4 + i as f32 * 0.18)), V3::new(0.1, 0.1, 0.1), glow);
    }

    // Neck and head.
    let neck_rot = 0.1 * (time * 0.7).sin() + c.gk * 1.1;
    let head_rot = c.gk * 0.5;
    let neck_p = bpt(V3::new(0.0, 0.35, 0.85));
    let head_p = neck_p + rx(V3::new(0.0, 1.05, 0.65), neck_rot);
    let neck_pt = move |p: V3| neck_p + rx(p, neck_rot);
    let head_pt = move |p: V3| head_p + rx(p, head_rot);
    ell(mb, neck_pt(V3::new(0.0, 0.25, 0.25)), V3::new(0.36, 0.45, 0.36), body);
    ell(mb, head_pt(V3::new(0.0, 0.0, 0.0)), V3::new(0.32 * 0.8, 0.32, 0.32 * 1.2), body);
    ell(mb, head_pt(V3::new(0.0, -0.12, 0.42)), V3::new(0.2 * 0.8, 0.2, 0.2 * 1.2), body);
    ell(mb, head_pt(V3::new(0.0, -0.08, 0.6)), V3::new(0.06, 0.06, 0.06), dark);
    for sx in [-1.0f32, 1.0] {
        beam(mb, head_pt(V3::new(sx * 0.2, 0.1, -0.05)), head_pt(V3::new(sx * 0.5, 0.42, -0.25)), 0.06, body);
        ell(mb, head_pt(V3::new(sx * 0.2, 0.08, 0.22)), V3::new(0.04, 0.04, 0.04), eye);
        // Branching glowing antlers.
        let mut x = sx * 0.14;
        let mut y = 0.22;
        let mut z = -0.05;
        for i in 0..5 {
            let t = i as f32;
            beam(mb, head_pt(V3::new(x, y, z)), head_pt(V3::new(x + sx * 0.2, y + 0.4, z)), 0.045 - t * 0.004, glow);
            let bx = x + sx * 0.2;
            let by = y + 0.4;
            beam(mb, head_pt(V3::new(bx, by, z)), head_pt(V3::new(bx + sx * 0.2, by + 0.4, z)), 0.028, glow);
            beam(mb, head_pt(V3::new(bx + sx * 0.2, by + 0.4, z)), head_pt(V3::new(bx + sx * 0.25, by + 0.7, z)), 0.02, glow);
            x += sx * 0.24;
            y += 0.46;
            z -= 0.1;
        }
        beam(mb, head_pt(V3::new(x, y, z)), head_pt(V3::new(x + sx * 0.15, y + 0.5, z)), 0.04, glow);
        let _ = glow_eye;
    }

    // Four legs.
    let feet = [(-0.4f32, 0.7f32), (0.4, 0.7), (-0.4, -0.75), (0.4, -0.75)];
    let lrot = [s, -s, -s, s];
    for (i, (lx, lz)) in feet.iter().enumerate() {
        let hp = bpt(V3::new(*lx, -0.35, *lz));
        let ang = lrot[i] * 0.45 * k;
        let shin_ang = (0.0f32).max(-(ph + if i % 2 == 1 { std::f32::consts::PI } else { 0.0 }).cos()) * 0.6 * k;
        let knee = hp + rx(V3::new(0.0, -1.1, 0.0), ang);
        let foot = knee + rx(V3::new(0.0, -1.05, 0.0), ang + shin_ang);
        beam(mb, hp, knee, 0.17, body);
        beam(mb, knee, foot, 0.11, body);
        ell(mb, foot + V3::new(0.0, -0.06, 0.0), V3::new(0.13, 0.1, 0.14), body_d);
    }
}

fn build_leviathan(mb: &mut MeshBuilder, c: &colossi::Colossus, time: f32) {
    let t = time + c.t0;
    let n = 34usize;
    let cc = [0.18, 0.42, 0.62, 1.0];
    let cb = [0.55, 0.82, 0.9, 1.0];
    let gold = [0.9, 0.85, 0.6, 1.0];
    let glow = [0.6, 1.0, 1.0, 1.0];
    let fin = [0.25, 0.6, 0.85, 1.0];
    let fin2 = [0.5, 0.85, 0.95, 1.0];
    let seg_dt = 3.3 / 34.0 * 4.5;
    for i in 0..n {
        let ti = t - i as f32 * seg_dt;
        let p = colossi::pose(&c.def, ti);
        let p2 = colossi::pose(&c.def, ti + 0.3);
        let pos = V3::new(p.x, p.y + (t * 1.5 - i as f32 * 0.5).sin() * 3.0, p.z);
        let mut fwd = V3::new(p2.x - p.x, p2.y - p.y, p2.z - p.z);
        if fwd.len() < 0.05 {
            fwd = V3::new(p.yaw.sin(), 0.0, p.yaw.cos());
        }
        let yaw = fwd.x.atan2(fwd.z);
        let sc = if i == 0 { 1.0 } else { 1.0 - (i as f32 / n as f32) * 0.62 };
        let tf = move |q: V3| pos + ry(q * sc, yaw);
        let ell = |mb: &mut MeshBuilder, q: V3, r: V3, col: [f32; 4]| {
            mb.ellipsoid(tf(q), r * sc, 7, 4, col, yaw);
        };
        let beam = |mb: &mut MeshBuilder, a: V3, b: V3, rad: f32, col: [f32; 4]| {
            mb.beam(tf(a), tf(b), rad * sc, col);
        };
        if i == 0 {
            ell(mb, V3::ZERO, V3::new(9.0 * 0.9, 9.0 * 0.75, 9.0 * 1.5), cc);
            ell(mb, V3::new(0.0, -2.4, 9.0), V3::new(6.0 * 0.85, 6.0 * 0.5, 6.0 * 1.2), cc);
            for sx in [-1.0f32, 1.0] {
                beam(mb, V3::new(sx * 5.0, 5.0, -3.0), V3::new(sx * 9.0, 10.5, -9.0), 1.3, gold);
                ell(mb, V3::new(sx * 6.4, 2.2, 6.0), V3::new(0.9, 0.9, 0.9), [0.7, 1.0, 0.95, 1.0]);
                beam(mb, V3::new(sx * 2.5, -4.2, 12.0), V3::new(sx * 2.5, -8.2, 12.5), 0.7, [0.95, 0.95, 0.9, 1.0]);
            }
            for j in 0..5 {
                let len = 5.0 - j as f32 * 0.5;
                beam(
                    mb,
                    V3::new(0.0, 6.5, 2.0 - j as f32 * 3.2),
                    V3::new(0.0, 6.5 + len, 2.0 - j as f32 * 3.2 - len * 0.6),
                    0.9,
                    [0.3, 0.6, 0.75, 1.0],
                );
            }
        } else {
            let tfac = (i as f32 / n as f32).min(1.0);
            let r = 6.5 - tfac * 4.0;
            ell(mb, V3::ZERO, V3::new(r * 0.95, r, r * 1.7), cc);
            ell(mb, V3::new(0.0, -r * 0.45, 0.0), V3::new(r * 0.85 * 0.8, r * 0.85 * 0.7, r * 0.85 * 1.6), cb);
            if i % 3 == 0 {
                beam(mb, V3::new(0.0, r * 0.8, 0.0), V3::new(0.0, r * 0.8 + r * 0.8, -r * 0.5), r * 0.3, gold);
            }
            if i % 6 == 2 {
                for sx in [-1.0f32, 1.0] {
                    let a = tf(V3::new(sx * r * 0.6, 0.0, 4.0));
                    let b = tf(V3::new(sx * r * 4.2, -r * 0.6, -1.0));
                    let d = tf(V3::new(sx * r * 3.6, -r * 0.9, -6.0));
                    let e = tf(V3::new(sx * r * 0.6, 0.0, -4.0));
                    mb.tri(a, b, d, fin);
                    mb.tri(a, d, e, fin);
                    mb.tri(a, e, d, fin2);
                    mb.tri(a, d, b, fin2);
                }
            }
            if i % 2 == 0 {
                ell(mb, V3::new(0.0, -4.5, 0.0), V3::new(1.2, 1.2, 1.2), glow);
            }
        }
    }
}

fn build_dynamic(g: &Game, opaque: &mut Vec<WorldVertex>, alpha: &mut Vec<WorldVertex>, distant: &mut Vec<WorldVertex>, glow: &mut Vec<WorldVertex>) {
    let focus = g.focus_point();
    let cam_f = (g.cam_target - g.cam_pos).norm();
    let mut cam_r = cam_f.cross(V3::UP).norm();
    if cam_r.len() < 0.01 {
        cam_r = V3::new(1.0, 0.0, 0.0);
    }
    let cam_u = cam_r.cross(cam_f).norm();

    // Distant floating islands: drawn with the far-sky fog so they read clearly.
    world::add_sky_isles(distant, focus.x, focus.z, 2);

    // Water surface first in the transparent list.
    add_water(alpha, focus, g.time, g.sky.sun_dir);

    // Drifting light motes around the player (dust, petals and fireflies).
    {
        let night = g.sky.star_alpha;
        let warm = if night > 0.3 { [0.78, 0.86, 1.0] } else { [1.0, 0.86, 0.70] };
        for i in 0..44 {
            let fi = i as f32;
            let ang = fi * 2.399 + g.time * (0.10 + (i % 5) as f32 * 0.03);
            let rad = 5.0 + (i % 9) as f32 * 3.4 + (g.time * 0.3 + fi).sin() * 1.2;
            let px = focus.x + ang.cos() * rad;
            let pz = focus.z + ang.sin() * rad;
            let py = focus.y + 0.9 + ((fi * 1.7).sin() * 0.5 + 0.5) * 3.2 + (g.time * 0.6 + fi * 0.7).sin() * 0.35;
            let tw = 0.5 + 0.5 * (g.time * 1.3 + fi * 1.7).sin();
            let col = [warm[0], warm[1], warm[2], (0.30 + 0.5 * tw) * (0.55 + 0.25 * (i % 3) as f32)];
            add_glow(glow, V3::new(px, py, pz), cam_r, cam_u, 0.16 + 0.09 * (i % 3) as f32, col);
        }
    }

    // Sky-isle waterfalls (additive ribbons) and ruin portals (additive swirl discs).
    world::add_waterfalls(glow, cam_r, focus.x, focus.z, 2);
    for s in world::sites_near(focus.x, focus.z, 230.0) {
        if !matches!(s.kind, world::Kind::Ruins) {
            continue;
        }
        let d = (s.pad_x - focus.x).hypot(s.pad_z - focus.z);
        if d > 225.0 {
            continue;
        }
        let (gx, gz) = world::rot_local(&s, 0.0, 6.5);
        let gy = world::height_at(gx, gz) + 2.85;
        let c = V3::new(gx, gy, gz);
        add_portal_quad(glow, c, cam_r, cam_u, 1.8, [1.0, 1.0, 1.0, 1.0]);
        add_glow(glow, c, cam_r, cam_u, 3.2, [0.42, 0.52, 1.0, 0.16]);
    }

    let p = &g.player;
    let show_player = g.screen != Screen::Title && p.pos.y.is_finite();
    if show_player {
        build_player(opaque, p, g.time);
        let fl = world::floor_at(p.pos.x, p.pos.z);
        add_shadow(alpha, p.pos.x, p.pos.z, fl + 0.06, 0.55, 0.48, 0.32);
    }

    // Elder Maren and the Dawnrest waystone.
    let epos = V3::new(g.elder.x, world::floor_at(g.elder.x, g.elder.y), g.elder.y);
    if epos.dist_xz(g.cam_pos) < 230.0 {
        let yaw = if show_player {
            (p.pos.x - epos.x).atan2(p.pos.z - epos.z)
        } else {
            0.35
        };
        let marker = g.quest == 0 || g.quest == 2;
        build_npc(opaque, epos, yaw, g.time, marker);
        add_shadow(alpha, epos.x, epos.z, epos.y + 0.055, 0.52, 0.5, 0.32);
    }

    // Enemies (LOD distance setting: small foes fade out first).
    for e in &g.enemies {
        if !e.alive || e.pos.dist_xz(g.cam_pos) > g.lod_dist + 15.0 {
            continue;
        }
        let flash = clamp(e.hurt_t / 0.24, 0.0, 1.0);
        match e.kind {
            EKind::Raider => build_goblin(opaque, e.pos, e.yaw, 0, flash, e.anim, e.windup),
            EKind::Brute => build_goblin(opaque, e.pos, e.yaw, 1, flash, e.anim, e.windup),
            EKind::Shaman => build_goblin(opaque, e.pos, e.yaw, 2, flash, e.anim, e.windup),
            EKind::Wisp => build_wisp(opaque, e.pos, e.anim, flash, e.chasing),
        }
        let fl = world::floor_at(e.pos.x, e.pos.z);
        let (sx, sz) = match e.kind {
            EKind::Brute => (0.80, 0.75),
            EKind::Shaman => (0.50, 0.46),
            _ => (0.46, 0.42),
        };
        add_shadow(alpha, e.pos.x, e.pos.z, fl + 0.07, sx, sz, 0.30);
        if e.kind == EKind::Wisp {
            let pulse = 0.5 + 0.5 * (g.time * 3.0 + e.anim).sin();
            add_glow(glow, e.pos, cam_r, cam_u, 2.6 + 0.4 * pulse, [0.58, 0.34, 1.0, 0.34 + 0.14 * pulse]);
        }
        if e.windup > 0.0 {
            // warning spark above a foe that is about to strike
            let c = if e.kind == EKind::Wisp { [0.72, 0.48, 1.0, 0.95] } else { [1.0, 0.40, 0.30, 0.95] };
            add_glow(glow, e.pos + V3::new(0.0, e.height + 0.35, 0.0), cam_r, cam_u, 0.8 + 0.22 * (g.time * 18.0).sin(), c);
        }
    }

    // Colossi: titans and stags with the world, leviathans in the far sky list.
    for c in &g.colossi {
        if c.def.is_levi() {
            if c.pos.dist_xz(g.cam_pos) > 2600.0 {
                continue;
            }
            let mut mb = MeshBuilder::new();
            build_leviathan(&mut mb, c, g.time);
            add_mb(distant, mb);
        } else {
            if c.pos.dist_xz(g.cam_pos) > (g.lod_dist * 1.8).max(160.0) {
                continue;
            }
            let mut mb = MeshBuilder::new();
            if c.def.typ == colossi::TITAN {
                build_titan(&mut mb, c, g.time);
            } else {
                build_stag(&mut mb, c, g.time);
            }
            add_mb(opaque, mb);
            let fl = world::floor_at(c.pos.x, c.pos.z);
            let rr = if c.def.typ == colossi::TITAN { 13.0 } else { 5.0 };
            add_shadow(alpha, c.pos.x, c.pos.z, fl + 0.08, rr, rr * 0.85, 0.22);
        }
    }

    // Wild mobs: the LOD distance setting stops small wildlife first, big beasts stay longer.
    for m in &g.mobs {
        let sp = m.sp();
        let mob_max = if sp.size < 3.0 { g.lod_dist } else { g.lod_dist * 1.7 };
        if m.pos.dist_xz(g.cam_pos) > mob_max {
            continue;
        }
        let mut sc = m.scale;
        if !m.alive {
            sc *= (1.0 - ((m.death_t - 0.6).max(0.0) * 2.5)).max(0.0);
        }
        if sc <= 0.01 {
            continue;
        }
        let flash = clamp(m.hit_t / 0.24, 0.0, 1.0);
        build_mob(opaque, m, flash, sc);
        if m.alive && sp.dom == mobs::LAND {
            let fl = world::floor_at(m.pos.x, m.pos.z);
            add_shadow(alpha, m.pos.x, m.pos.z, fl + 0.06, (0.38 * sp.size).clamp(0.12, 2.2), (0.34 * sp.size).clamp(0.12, 2.0), 0.24);
        }
    }

    // Loot pickups (detail distance setting).
    for l in &g.loot {
        if l.pos.dist_xz(g.cam_pos) > g.detail_dist.max(60.0) {
            continue;
        }
        let bob = (l.t * 3.0 + l.spin).sin() * 0.10;
        let c = l.pos + V3::new(0.0, 0.25 + bob, 0.0);
        let (col, glow_c) = match l.kind {
            0 => ([1.0, 0.80, 0.28, 1.0], [1.0, 0.76, 0.26, 0.52]),
            1 => ([1.0, 0.34, 0.42, 1.0], [1.0, 0.28, 0.36, 0.48]),
            _ => ([0.42, 1.0, 0.72, 1.0], [0.36, 1.0, 0.68, 0.44]),
        };
        // little spinning crystal
        let ry = 0.30 + 0.05 * (l.spin * 2.0).sin();
        add_octahedron(opaque, c, 0.15, ry, 0.15, col);
        add_glow(glow, c, cam_r, cam_u, 1.05, glow_c);
    }

    // Hostile projectiles.
    for pr in &g.projectiles {
        let c = pr.pos;
        add_octahedron(alpha, c, 0.24, 0.24, 0.24, [pr.color[0] * 0.7 + 0.3, pr.color[1] * 0.7 + 0.2, pr.color[2] * 0.7 + 0.2, 0.95]);
        add_glow(glow, c, cam_r, cam_u, 1.25, [pr.color[0], pr.color[1], pr.color[2], 0.72]);
        add_glow(glow, c, cam_r, cam_u, 0.50, [1.0, 0.94, 1.0, 0.85]);
    }

    // Expanding additive ground rings with an ease-out and squared fade (HTML RingFX).
    for r in &g.rings {
        let t = 1.0 - (r.life / r.max_life).clamp(0.0, 1.0);
        let a = (1.0 - t) * (1.0 - t);
        let col = [r.color[0], r.color[1], r.color[2], r.color[3] * a * 1.4];
        add_ground_ring(glow, r.pos, r.radius, 0.16 + 0.34 * (1.0 - t), col, 48);
    }

    // Additive glow particles: shrink to 20 %, fade in fast and out softly (HTML Particles).
    for pt in &g.particles {
        let t = 1.0 - (pt.life / pt.max_life).clamp(0.0, 1.0);
        let fade = ((1.0 - t) * 2.2).min(1.0) * (t * 12.0 + 0.2).min(1.0);
        let size = pt.size * (1.0 - 0.8 * t) * 1.35;
        let col = [pt.color[0], pt.color[1], pt.color[2], pt.color[3] * fade * 1.25];
        add_glow(glow, pt.pos, cam_r, cam_u, size, col);
    }

    // Ribbon trails: sword swings, dodge dashes and fast-flight wing trails.
    for tr in &g.trails {
        add_trail(glow, &tr.pts, g.cam_pos, tr.width, tr.color);
    }

    // Waystone halos make distant landmarks readable at night.
    for (i, s) in world::sites_near(focus.x, focus.z, 210.0).iter().enumerate() {
        let d = (s.pad_x - focus.x).hypot(s.pad_z - focus.z);
        if d > 205.0 {
            continue;
        }
        let y = world::height_at(s.pad_x, s.pad_z);
        let pulse = 0.5 + 0.5 * (g.time * 2.0 + i as f32 * 1.7).sin();
        let top = V3::new(s.pad_x, y + if matches!(s.kind, world::Kind::Tree | world::Kind::Legendary | world::Kind::Capital) { 10.5 } else { 6.4 }, s.pad_z);
        let size = if matches!(s.kind, world::Kind::Tree | world::Kind::Legendary | world::Kind::Capital) { 3.4 } else { 2.1 };
        add_glow(glow, top, cam_r, cam_u, size * 1.9 * (0.9 + 0.15 * pulse), [0.45, 0.92, 1.0, 0.30 + 0.12 * pulse]);
        add_glow(glow, top, cam_r, cam_u, size * 0.8, [0.86, 1.0, 1.0, 0.70 + 0.25 * pulse]);
    }
}


/// Debug helper for the desktop preview tool: all world vertices for the current frame.
pub fn debug_frame_vertices(g: &Game) -> (Vec<WorldVertex>, Vec<WorldVertex>, Vec<WorldVertex>) {
    let mut opaque = Vec::new();
    let mut alpha = Vec::new();
    let mut distant = Vec::new();
    let mut glow = Vec::new();
    build_dynamic(g, &mut opaque, &mut alpha, &mut distant, &mut glow);
    let focus = g.focus_point();
    let pcx = (focus.x / world::CHUNK).floor() as i32;
    let pcz = (focus.z / world::CHUNK).floor() as i32;
    let r = g.load_radius().clamp(3, 6);
    for dz in -r..=r {
        for dx in -r..=r {
            if dx * dx + dz * dz > r * r + 3 {
                continue;
            }
            let mesh = world::build_chunk(pcx + dx, pcz + dz);
            mesh.append_to(&mut opaque);
        }
    }
    opaque.extend(distant);
    (opaque, alpha, glow)
}
