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
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_DEPTH_ATTACHMENT: u32 = 0x8D00;
const GL_RENDERBUFFER: u32 = 0x8D41;
const GL_DEPTH_COMPONENT16: u32 = 0x81A5;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_TEXTURE0: u32 = 0x84C0;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_LINEAR: u32 = 0x2601;
const GL_CLAMP_TO_EDGE: u32 = 0x812F;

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
    fn glUniform1i(loc: i32, v: i32);
    fn glActiveTexture(tex: u32);
    fn glBindTexture(target: u32, tex: u32);
    fn glGenTextures(n: i32, tex: *mut u32);
    fn glDeleteTextures(n: i32, tex: *const u32);
    fn glTexImage2D(target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, ty: u32, pixels: *const c_void);
    fn glTexParameteri(target: u32, pname: u32, param: i32);
    fn glGenFramebuffers(n: i32, fbs: *mut u32);
    fn glBindFramebuffer(target: u32, fb: u32);
    fn glDeleteFramebuffers(n: i32, fbs: *const u32);
    fn glFramebufferTexture2D(target: u32, attachment: u32, textarget: u32, tex: u32, level: i32);
    fn glGenRenderbuffers(n: i32, rbs: *mut u32);
    fn glBindRenderbuffer(target: u32, rb: u32);
    fn glDeleteRenderbuffers(n: i32, rbs: *const u32);
    fn glRenderbufferStorage(target: u32, format: u32, w: i32, h: i32);
    fn glFramebufferRenderbuffer(target: u32, attachment: u32, rbtarget: u32, rb: u32);
    fn glCheckFramebufferStatus(target: u32) -> u32;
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
// Sine-free hash. The old sin-based fbm chain cost 20 noise calls on every ground pixel,
// which was the main GPU bottleneck on phones. This is the same look at a fraction of the cost.
float hash21(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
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
// ---- procedural surface textures (ports of the HTML ground / masonry / shingle / plaster / bark / rock / leaf maps) ----
vec3 texGround(vec2 uv) {
    float n = vnoise(uv * 5.0);
    float m = vnoise(uv * 15.5);
    float s = vnoise(vec2(uv.x * 16.0 + uv.y * 5.0, uv.y * 2.2 - uv.x * 1.2));
    float blade = s > 0.66 ? 0.09 : 0.0;
    float l = 0.80 + (n - 0.5) * 0.40 + (m - 0.5) * 0.34 + blade;
    // Patches drift from lush green to warm gold, like real meadow grass.
    float t = clamp(n * 1.4 - 0.2, 0.0, 1.0);
    vec3 tint = mix(vec3(0.90, 1.04, 0.96), vec3(1.10, 1.02, 0.88), t);
    return tint * l;
}
vec3 texMasonry(vec2 uv) {
    float rows = 8.0;
    float row = floor(uv.y * rows);
    float by = fract(uv.y * rows);
    float off = mod(row, 2.0) * 0.5;
    float cx = uv.x * 4.0 + off;
    float col = floor(cx);
    float bx = fract(cx);
    float w = (vnoise(uv * 24.0) - 0.5) * 0.06;
    float ex = min(bx, 1.0 - bx) + w;
    float ey = min(by, 1.0 - by) * 0.5 + w;
    float mortar = (ex < 0.035 || ey < 0.035) ? 1.0 : 0.0;
    float tone = 0.74 + hash21(vec2(mod(col, 4.0), row)) * 0.24;
    float n = vnoise(uv * 26.0);
    float pit = n > 0.72 ? 0.88 : 1.0;
    float bevel = by < 0.14 ? 1.10 : (by > 0.84 ? 0.84 : (bx < 0.07 ? 1.06 : (bx > 0.93 ? 0.88 : 1.0)));
    float moss = (vnoise(uv * 4.0) > 0.62 && (mortar > 0.5 || by > 0.75)) ? 1.0 : 0.0;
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
    float l = gap > 0.5 ? 0.42 : (0.74 + hash21(vec2(mod(col, 8.0), row)) * 0.24) * (0.80 + by * 0.32) * (0.92 + vnoise(uv * 36.0) * 0.16);
    return vec3(l, l * 0.97, l * 0.94);
}
vec3 texPlaster(vec2 uv) {
    float n = vnoise(uv * 6.0);
    float g = vnoise(uv * 44.0);
    float l = 0.88 + (n - 0.5) * 0.40 + (g - 0.5) * 0.22;
    return vec3(l, l * 0.985, l * 0.95);
}
vec3 texWood(vec2 uv) {
    float n = vnoise(vec2(uv.x * 10.0, uv.y * 2.5));
    float n2 = vnoise(vec2(uv.x * 34.0, uv.y * 5.0));
    float plank = fract(uv.x * 4.0) < 0.04 ? 0.6 : 1.0;
    float l = (0.60 + n * 0.45 - (n2 > 0.62 ? 0.18 : 0.0)) * plank;
    return vec3(l, l * 0.96, l * 0.90);
}
vec3 texRock(vec2 uv) {
    float n = vnoise(uv * 6.0);
    float r = vnoise(uv * 15.0);
    float crack = r > 0.82 ? 0.62 : 1.0;
    float l = (0.62 + n * 0.42) * crack;
    return vec3(l, l * 0.98, l * 0.95);
}
vec3 texLeaf(vec2 uv) {
    float n = vnoise(uv * 13.0);
    float g = vnoise(uv * 40.0);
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
        float edge = smoothstep(0.0, 0.32, u.x) * smoothstep(0.0, 0.32, 1.0 - u.x);
        float s = sin(u.x * 46.0 + u_time * 0.4) * 0.5 + 0.6;
        // soft lip at the top; the tail thins out into mist instead of ending in a hard bar
        float fall = smoothstep(0.0, 0.07, u.y) * (1.0 - smoothstep(0.22, 0.80, u.y) * 0.95);
        // distant islands fade into the sky, so their ribbons must fade too
        float near = 1.0 - smoothstep(180.0, 420.0, v_dist);
        float k = (streak * 0.60 + 0.40) * s * edge * fall * near;
        vec3 c = vec3(0.76, 0.92, 1.0) * k;
        gl_FragColor = vec4(c * base.rgb, edge * fall * near * 0.80 * alpha);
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
    if (mat > 14.5 && mat < 15.5) {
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
    // ---- characters (16): soft cloth, skin and fur shading with a cool sky rim ----
    if (mat > 15.5) {
        vec3 n = normalize(v_norm + vec3(0.0, 0.0001, 0.0));
        vec3 V = normalize(u_cam_pos - v_wpos);
        float diff = max(dot(n, u_sun_dir), 0.0);
        float wrap = max(dot(n, u_sun_dir) * 0.55 + 0.45, 0.0);
        float sky = 0.5 + 0.5 * n.y;
        float rim = pow(1.0 - clamp(dot(n, V), 0.0, 1.0), 2.2);
        vec3 amb = u_ambient * mix(0.80, 1.0, sky) * 1.04;
        vec3 c = col * (amb * 0.92 + u_sun_color * (diff * 0.60 + wrap * 0.34));
        c += (vec3(0.60, 0.72, 0.96) * 0.42 + u_sun_color * 0.25) * rim * 0.34;
        c = max(c, v_color.rgb * 0.32);
        gl_FragColor = vec4(mix(c, u_fog_color, fogAmt()), alpha);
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
        // fine surface grain so structures and foliage are not flat colour (terrain has its own map)
        if (mat < 0.5 || mat > 1.5) {
            vec2 q = v_rel.xz * 0.70 + vec2(v_rel.y * 0.31, v_rel.y * 0.17);
            float g = vnoise(q);
            col *= 0.93 + 0.14 * g;
        }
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
    // Terrain: slow cloud shadows drift over the land and a small tone drop keeps bright fields
    // from clipping, so the grass texture stays visible at noon.
    if (mat > 0.5 && mat < 1.5) {
        float cs = vnoise(v_wpos.xz * 0.011 + vec2(u_time * 0.040, u_time * 0.018));
        col *= (1.0 - 0.22 * smoothstep(0.50, 0.80, cs)) * 0.96;
    }
    gl_FragColor = vec4(mix(col, u_fog_color, fogAmt()), alpha);
}
"#;

const UI_VS: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec2 a_uv;
attribute vec4 a_color;
uniform vec2 u_screen;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    vec2 p = vec2(a_pos.x / u_screen.x * 2.0 - 1.0, 1.0 - a_pos.y / u_screen.y * 2.0);
    gl_Position = vec4(p, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
}
"#;
const UI_FS: &str = r#"#version 100
precision mediump float;
uniform sampler2D u_tex;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    // Straight-alpha atlas sprite times the vertex tint. Untextured shapes sample
    // the white texel block, so they keep their flat colour.
    gl_FragColor = texture2D(u_tex, v_uv) * v_color;
}
"#;

// Fullscreen copy of the low-resolution scene target to the screen.
const UP_VS: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec2 a_uv;
varying vec2 v_uv;
void main() {
    gl_Position = vec4(a_pos, 0.0, 1.0);
    v_uv = a_uv;
}
"#;
const UP_FS: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
uniform sampler2D u_tex;
void main() {
    vec3 c = texture2D(u_tex, v_uv).rgb;
    // Mild saturation lift and a soft vignette give the frame a richer, painted look.
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(vec3(l), c, 1.12);
    float d = distance(v_uv, vec2(0.5, 0.5));
    c *= 1.0 - smoothstep(0.48, 1.05, d) * 0.26;
    gl_FragColor = vec4(c, 1.0);
}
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

/// Low-resolution scene target. The scene is drawn into this FBO and then copied to the
/// window with one texture quad, so high-DPI phones do not pay for every screen pixel.
struct RenderTarget {
    fbo: u32,
    tex: u32,
    depth: u32,
    w: i32,
    h: i32,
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
    a_u_uv: i32,
    a_u_color: i32,
    u_u_tex: i32,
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
    up_prog: u32,
    a_up_pos: i32,
    a_up_uv: i32,
    u_up_tex: i32,
    rt: Option<RenderTarget>,
    rt_broken: bool,
    dyn_vbo: u32,
    ui_vbo: u32,
    ui_tex: u32,
    chunks: HashMap<(i32, i32), GpuChunk>,
    last_generation: u64,
    last_generation_known: bool,
    last_gfx: u32,
    last_gfx_known: bool,
    last_deform: u32,
    last_deform_known: bool,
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
            let up_prog = link_program(UP_VS, UP_FS)?;
            let mut dyn_vbo = 0u32;
            let mut ui_vbo = 0u32;
            glGenBuffers(1, &mut dyn_vbo);
            glGenBuffers(1, &mut ui_vbo);
            // Button atlas texture (decoded from the embedded pack).
            let mut ui_tex = 0u32;
            {
                let a = crate::assets::atlas();
                glGenTextures(1, &mut ui_tex);
                glBindTexture(GL_TEXTURE_2D, ui_tex);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE as i32);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE as i32);
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as i32, a.w as i32, a.h as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, a.px.as_ptr() as *const c_void);
                glBindTexture(GL_TEXTURE_2D, 0);
            }
            Ok(Renderer {
                world_prog,
                ui_prog,
                a_w_pos: glGetAttribLocation(world_prog, cstr("a_pos\0")),
                a_w_norm: glGetAttribLocation(world_prog, cstr("a_norm\0")),
                a_w_color: glGetAttribLocation(world_prog, cstr("a_color\0")),
                a_w_mat: glGetAttribLocation(world_prog, cstr("a_mat\0")),
                a_w_uv: glGetAttribLocation(world_prog, cstr("a_uv\0")),
                a_u_pos: glGetAttribLocation(ui_prog, cstr("a_pos\0")),
                a_u_uv: glGetAttribLocation(ui_prog, cstr("a_uv\0")),
                a_u_color: glGetAttribLocation(ui_prog, cstr("a_color\0")),
                u_u_tex: glGetUniformLocation(ui_prog, cstr("u_tex\0")),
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
                up_prog,
                a_up_pos: glGetAttribLocation(up_prog, cstr("a_pos\0")),
                a_up_uv: glGetAttribLocation(up_prog, cstr("a_uv\0")),
                u_up_tex: glGetUniformLocation(up_prog, cstr("u_tex\0")),
                rt: None,
                rt_broken: false,
                dyn_vbo,
                ui_vbo,
                ui_tex,
                chunks: HashMap::new(),
                last_generation: 0,
                last_generation_known: false,
                last_gfx: 0,
                last_gfx_known: false,
                last_deform: 0,
                last_deform_known: false,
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
        let mut quota = if g.prerender.is_some() { 10 } else if self.chunks.is_empty() { 30 } else { 3 };
        // Skills reshape the ground: rebuild only the chunks the blast touches (HTML retileChunk).
        let dv = world::deform_ver();
        if !self.last_deform_known || self.last_deform != dv {
            self.last_deform_known = true;
            self.last_deform = dv;
            let stale: Vec<(i32, i32)> = self.chunks.keys().copied().filter(|&(cx, cz)| world::chunk_deformed(cx, cz)).collect();
            for k in stale {
                if let Some(c) = self.chunks.remove(&k) {
                    unsafe {
                        glDeleteBuffers(1, &c.vbo);
                        glDeleteBuffers(1, &c.ibo);
                    }
                }
            }
            quota = quota.max(8);
        }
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

    /// Make sure the low-resolution target exists at (tw, th). Returns false when the driver
    /// cannot give a complete framebuffer; the caller then draws straight to the window.
    fn ensure_target(&mut self, tw: i32, th: i32) -> bool {
        if self.rt_broken {
            return false;
        }
        if let Some(t) = &self.rt {
            if t.w == tw && t.h == th {
                return true;
            }
        }
        self.free_target();
        unsafe {
            let mut fbo = 0u32;
            let mut tex = 0u32;
            let mut depth = 0u32;
            glGenTextures(1, &mut tex);
            glBindTexture(GL_TEXTURE_2D, tex);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE as i32);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE as i32);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as i32, tw, th, 0, GL_RGBA, GL_UNSIGNED_BYTE, ptr::null());
            glBindTexture(GL_TEXTURE_2D, 0);
            glGenRenderbuffers(1, &mut depth);
            glBindRenderbuffer(GL_RENDERBUFFER, depth);
            glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT16, tw, th);
            glGenFramebuffers(1, &mut fbo);
            glBindFramebuffer(GL_FRAMEBUFFER, fbo);
            glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
            glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, depth);
            let status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            glBindRenderbuffer(GL_RENDERBUFFER, 0);
            if status != GL_FRAMEBUFFER_COMPLETE {
                crate::android::log(&format!("render target incomplete: 0x{status:x}; drawing direct"));
                self.rt_broken = true;
                glDeleteFramebuffers(1, &fbo);
                glDeleteRenderbuffers(1, &depth);
                glDeleteTextures(1, &tex);
                return false;
            }
            self.rt = Some(RenderTarget { fbo, tex, depth, w: tw, h: th });
            true
        }
    }

    fn free_target(&mut self) {
        if let Some(t) = self.rt.take() {
            unsafe {
                glDeleteFramebuffers(1, &t.fbo);
                glDeleteRenderbuffers(1, &t.depth);
                glDeleteTextures(1, &t.tex);
            }
        }
    }

    /// Blit the scene target to the window.
    fn blit_target(&mut self, w: i32, h: i32) {
        let Some(t) = &self.rt else { return };
        unsafe {
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            glViewport(0, 0, w, h);
            glDisable(GL_DEPTH_TEST);
            glDepthMask(0);
            glDisable(GL_BLEND);
            glUseProgram(self.up_prog);
            glActiveTexture(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, t.tex);
            glUniform1i(self.u_up_tex, 0);
            let quad: [f32; 24] = [
                -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0,
                -1.0, -1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0, 0.0, 1.0,
            ];
            glBindBuffer(GL_ARRAY_BUFFER, self.ui_vbo);
            glBufferData(GL_ARRAY_BUFFER, quad.len() as isize * 4, quad.as_ptr() as *const c_void, GL_DYNAMIC_DRAW);
            if self.a_up_pos >= 0 {
                glEnableVertexAttribArray(self.a_up_pos as u32);
                glVertexAttribPointer(self.a_up_pos as u32, 2, GL_FLOAT, GL_FALSE, 16, 0 as *const c_void);
            }
            if self.a_up_uv >= 0 {
                glEnableVertexAttribArray(self.a_up_uv as u32);
                glVertexAttribPointer(self.a_up_uv as u32, 2, GL_FLOAT, GL_FALSE, 16, 8 as *const c_void);
            }
            glDrawArrays(GL_TRIANGLES, 0, 6);
            glBindTexture(GL_TEXTURE_2D, 0);
            glDepthMask(1);
            glEnable(GL_DEPTH_TEST);
        }
    }

    /// Draw a frame. `scale` (0.5 .. 1.0) sets the internal render resolution; the result is
    /// upscaled to the window. A scale of 1.0 draws directly to the window.
    pub fn render(&mut self, g: &Game, w: i32, h: i32, scale: f32) {
        if w <= 1 || h <= 1 {
            return;
        }
        let scale = clamp(scale, 0.4, 1.0);
        if scale >= 0.995 {
            self.free_target();
            unsafe { glBindFramebuffer(GL_FRAMEBUFFER, 0) };
            self.render_scene(g, w, h);
            return;
        }
        // Cap the internal width at 1920 px so very high-DPI screens stay fast.
        let mut tw = (w as f32 * scale).round().max(2.0);
        let mut th = (h as f32 * scale).round().max(2.0);
        if tw > 1920.0 {
            let k = 1920.0 / tw;
            tw = 1920.0;
            th = (th * k).round().max(2.0);
        }
        if self.ensure_target(tw as i32, th as i32) {
            unsafe { glBindFramebuffer(GL_FRAMEBUFFER, self.rt.as_ref().unwrap().fbo) };
            self.render_scene(g, tw as i32, th as i32);
            self.blit_target(w, h);
        } else {
            unsafe { glBindFramebuffer(GL_FRAMEBUFFER, 0) };
            self.render_scene(g, w, h);
        }
    }

    fn render_scene(&mut self, g: &Game, w: i32, h: i32) {
        self.ensure_chunks(g);
        // 2D geometry (sky, HUD, menus) is built in window pixels (`g.w`, `g.h`), the same
        // space as touch input. Map it with that size so the FBO target (scaled or capped)
        // does not magnify the UI; the target is then upscaled to the window 1:1.
        let (uw, uh) = (g.w, g.h);
        let pal = &g.sky;
        unsafe {
            glViewport(0, 0, w, h);
            glClearColor(pal.fog[0], pal.fog[1], pal.fog[2], 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            // ---- sky (2D) ----
            self.ui_batch.clear();
            g.build_sky(&mut self.ui_batch);
            let sky_len = self.ui_batch.v.len();
            draw_ui_slice(self.ui_prog, self.ui_vbo, self.ui_tex, self.a_u_pos, self.a_u_uv, self.a_u_color, self.u_screen, self.u_u_tex, &self.ui_batch.v[..sky_len], uw, uh);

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
            draw_ui_slice(self.ui_prog, self.ui_vbo, self.ui_tex, self.a_u_pos, self.a_u_uv, self.a_u_color, self.u_screen, self.u_u_tex, ui_tail, uw, uh);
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
        self.free_target();
        unsafe {
            glDeleteBuffers(1, &self.dyn_vbo);
            glDeleteBuffers(1, &self.ui_vbo);
            glDeleteTextures(1, &self.ui_tex);
        }
    }
}

unsafe fn draw_ui_slice(prog: u32, vbo: u32, tex: u32, a_pos: i32, a_uv: i32, a_color: i32, u_screen: i32, u_tex: i32, verts: &[UiVertex], w: f32, h: f32) {
    if verts.is_empty() {
        return;
    }
    glUseProgram(prog);
    glUniform2f(u_screen, w, h);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, tex);
    glUniform1i(u_tex, 0);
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
    if a_uv >= 0 {
        glEnableVertexAttribArray(a_uv as u32);
        glVertexAttribPointer(a_uv as u32, 2, GL_FLOAT, GL_FALSE, stride, 8 as *const c_void);
    }
    if a_color >= 0 {
        glEnableVertexAttribArray(a_color as u32);
        glVertexAttribPointer(a_color as u32, 4, GL_FLOAT, GL_FALSE, stride, 16 as *const c_void);
    }
    glDrawArrays(GL_TRIANGLES, 0, verts.len() as i32);
    glBindTexture(GL_TEXTURE_2D, 0);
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
    add_shadow_yaw(out, x, z, y, rx, rz, 0.0, alpha);
}

/// Soft two-ring elliptical ground shadow. Rim vertices follow the terrain height so the shadow
/// hugs slopes, and `yaw` turns the ellipse around Y (houses and tents).
fn add_shadow_yaw(out: &mut Vec<WorldVertex>, x: f32, z: f32, y: f32, rx: f32, rz: f32, yaw: f32, alpha: f32) {
    let c = V3::new(x, y, z);
    let (sy, cy) = yaw.sin_cos();
    let conform = (world::height_at(x, z) - y).abs() < 3.0;
    for (rad_mul, a_mul) in [(1.0, 1.0), (1.38, 0.34)] {
        let segs = 20usize;
        let col = [0.0, 0.0, 0.02, alpha * a_mul];
        let rrx = rx * rad_mul;
        let rrz = rz * rad_mul;
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let (lx0, lz0) = (a0.cos() * rrx, a0.sin() * rrz);
            let (lx1, lz1) = (a1.cos() * rrx, a1.sin() * rrz);
            let (wx0, wz0) = (x + lx0 * cy + lz0 * sy, z - lx0 * sy + lz0 * cy);
            let (wx1, wz1) = (x + lx1 * cy + lz1 * sy, z - lx1 * sy + lz1 * cy);
            let gy0 = if conform { world::height_at(wx0, wz0) + 0.09 } else { y + 0.01 };
            let gy1 = if conform { world::height_at(wx1, wz1) + 0.09 } else { y + 0.01 };
            out.push(WorldVertex::new(c, V3::ZERO, col));
            out.push(WorldVertex::new(V3::new(wx0, gy0, wz0), V3::ZERO, col));
            out.push(WorldVertex::new(V3::new(wx1, gy1, wz1), V3::ZERO, col));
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

/// Ground ring drawn as rotating dashes (rune circles and target markers).
fn add_ground_dash_ring(out: &mut Vec<WorldVertex>, c: V3, radius: f32, thick: f32, col: [f32; 4], segs: usize, duty: f32, rot: f32) {
    let r0 = (radius - thick * 0.5).max(0.05);
    let r1 = radius + thick * 0.5;
    let n = V3::ZERO;
    let segs = segs.max(3);
    let span = std::f32::consts::TAU / segs as f32;
    let steps = 4usize;
    for i in 0..segs {
        let a0 = rot + i as f32 * span;
        let a1 = a0 + span * duty.clamp(0.1, 1.0);
        for k in 0..steps {
            let t0 = a0 + (a1 - a0) * k as f32 / steps as f32;
            let t1 = a0 + (a1 - a0) * (k + 1) as f32 / steps as f32;
            let a = V3::new(c.x + t0.cos() * r0, c.y, c.z + t0.sin() * r0);
            let b = V3::new(c.x + t0.cos() * r1, c.y, c.z + t0.sin() * r1);
            let d = V3::new(c.x + t1.cos() * r1, c.y, c.z + t1.sin() * r1);
            let e = V3::new(c.x + t1.cos() * r0, c.y, c.z + t1.sin() * r0);
            out.push(WorldVertex::new(a, n, col));
            out.push(WorldVertex::new(b, n, col));
            out.push(WorldVertex::new(d, n, col));
            out.push(WorldVertex::new(a, n, col));
            out.push(WorldVertex::new(d, n, col));
            out.push(WorldVertex::new(e, n, col));
        }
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

/// Local-space rig helper for characters and wildlife. Positions and sizes are in model units
/// (1 unit = 1 metre at scale 1) and are placed by the entity's base, facing and scale.
#[derive(Clone, Copy)]
struct Rig {
    base: V3,
    r: V3,
    u: V3,
    f: V3,
    yaw: f32,
    sc: f32,
}

impl Rig {
    fn new(base: V3, yaw: f32, sc: f32) -> Self {
        Rig {
            base,
            r: V3::new(yaw.cos(), 0.0, -yaw.sin()),
            u: V3::UP,
            f: V3::new(yaw.sin(), 0.0, yaw.cos()),
            yaw,
            sc,
        }
    }
    fn p(&self, l: [f32; 3]) -> V3 {
        self.base + self.r * (l[0] * self.sc) + self.u * (l[1] * self.sc) + self.f * (l[2] * self.sc)
    }
    /// Ellipsoid with radii along local right (rx), up (ry) and forward (rz).
    fn ell(&self, mb: &mut MeshBuilder, l: [f32; 3], rx: f32, ry: f32, rz: f32, col: [f32; 4]) {
        mb.ellipsoid(self.p(l), V3::new(rx * self.sc, ry * self.sc, rz * self.sc), 7, 4, col, self.yaw);
    }
    /// Tapered round limb or horn between two local points.
    fn tap(&self, mb: &mut MeshBuilder, a: [f32; 3], b: [f32; 3], r0: f32, r1: f32, col: [f32; 4]) {
        mb.taper(self.p(a), self.p(b), r0 * self.sc, r1 * self.sc, 6, col);
    }
    /// Limb segment hanging from `from` with swing angle `ang` (positive = forward). Returns the end.
    fn seg(&self, mb: &mut MeshBuilder, from: [f32; 3], ang: f32, len: f32, r0: f32, r1: f32, col: [f32; 4]) -> [f32; 3] {
        let to = seg_end(from, ang, len);
        self.tap(mb, from, to, r0, r1, col);
        to
    }
    /// Local box with half extents along right, up and forward, tilted by `pitch` around right.
    fn lbox(&self, mb: &mut MeshBuilder, c: [f32; 3], hx: f32, hy: f32, hz: f32, pitch: f32, col: [f32; 4]) {
        let (s, co) = pitch.sin_cos();
        let ax = self.r * (hx * self.sc);
        let ay = (self.u * co - self.f * s) * (hy * self.sc);
        let az = (self.f * co + self.u * s) * (hz * self.sc);
        mb.box_axes(self.p(c), ax, ay, az, col);
    }
    /// Flat panel on side `sx` (+1 right, -1 left) raised by `flap` radians around the body axis.
    fn wing(&self, mb: &mut MeshBuilder, c: [f32; 3], sx: f32, hx: f32, hy: f32, hz: f32, flap: f32, col: [f32; 4]) {
        let ax = (self.r * flap.cos() + self.u * (sx * flap.sin())) * (hx * self.sc);
        let ay = self.u * (hy * self.sc);
        let az = self.f * (hz * self.sc);
        mb.box_axes(self.p(c), ax, ay, az, col);
    }
}

fn seg_end(from: [f32; 3], ang: f32, len: f32) -> [f32; 3] {
    [from[0], from[1] - ang.cos() * len, from[2] + ang.sin() * len]
}

fn build_player(out: &mut Vec<WorldVertex>, p: &Player, time: f32, charge_m: f32) {
    let mut mb = MeshBuilder::new();
    mb.set_mat(crate::mesh::MAT_CHAR);
    let rig = Rig::new(p.pos, p.yaw, 1.0);
    let (r, f, u) = (rig.r, rig.f, rig.u);
    let speed = (p.vel.x * p.vel.x + p.vel.z * p.vel.z).sqrt();
    let move_f = clamp(speed / 6.0, 0.0, 1.25);
    let walk = move_f.min(1.0);
    let phase = p.anim_t * 9.0;
    let stride = phase.sin() * 0.62 * walk;
    let breathe = (time * 1.7).sin() * 0.012;

    // ---- pose: walk cycle, fly, jump, attack, dodge and hurt blend into one skeleton ----
    let mut leg_l = stride;
    let mut leg_r = -stride;
    let mut arm_l = -stride * 0.85;
    let mut arm_r = stride * 0.85;
    let mut elbow_l = 0.28 + 0.30 * walk;
    let mut elbow_r = 0.28 + 0.30 * walk;
    let mut lean = 0.05 + 0.08 * move_f;
    let mut bob = (phase * 2.0).sin().abs() * 0.05 * walk + breathe;
    let mut twist = phase.sin() * 0.10 * walk;
    let mut brace = 0.0;
    if p.fly {
        leg_l = -0.42;
        leg_r = -0.30;
        arm_l = -0.95;
        arm_r = -0.95;
        elbow_l = 0.20;
        elbow_r = 0.20;
        lean = 0.62;
        bob = breathe;
        twist = 0.0;
    } else if !p.on_ground {
        leg_l = 0.62;
        leg_r = -0.30;
        arm_l = 0.85;
        arm_r = -0.55;
        elbow_l = 0.55;
        elbow_r = 0.35;
        lean = 0.10;
        twist = 0.0;
    }
    if let Some(a) = &p.attack {
        if a.kind == 8 {
            // Hold-to-charge casting pose (HTML attack kind 8).
            let m = charge_m.clamp(0.0, 1.0);
            let k = m;
            let sh = (a.t * 38.0).sin() * 0.06 * (m + 0.2);
            arm_l = 2.95 * k + sh;
            arm_r = 2.95 * k - sh;
            elbow_l = 0.45 - m * 0.25;
            elbow_r = 0.45 - m * 0.25;
            leg_l = 0.3 + m * 0.5;
            leg_r = 0.2 + m * 0.5;
            lean = -0.16 * k - m * 0.1;
            bob = -0.08 - m * 0.12;
            twist = sh;
            brace = 0.0;
        } else if a.kind == 11 {
            // Instant cast: both arms thrust forward with a forward body snap.
            let at = clamp(a.t / a.dur, 0.0, 1.0);
            let k = (at * std::f32::consts::PI).sin();
            let snap = (at * 3.2).min(1.0);
            arm_r = 1.18 + 0.62 * k;
            arm_l = 1.10 + 0.58 * k;
            elbow_r = 0.25 + 0.30 * (1.0 - k);
            elbow_l = 0.28 + 0.34 * (1.0 - k);
            leg_l = 0.30 * k + 0.18 * snap;
            leg_r = -0.34 * k - 0.10 * snap;
            lean = 0.34 * k;
            bob = 0.05 * k;
            twist = 0.22 * k;
            brace = 0.14 * k;
        } else if a.kind == 10 {
            // Super cast: body arches back, both arms rise high and shake with power.
            let at = clamp(a.t / a.dur, 0.0, 1.0);
            let k = (at * std::f32::consts::PI).sin().max(0.0);
            let sh = (a.t * 30.0).sin() * 0.07 * k;
            arm_l = 2.85 * k + sh;
            arm_r = 2.85 * k - sh;
            elbow_l = 0.32 - 0.14 * k;
            elbow_r = 0.32 - 0.14 * k;
            leg_l = 0.40 * k;
            leg_r = 0.22 * k;
            lean = -0.32 * k;
            bob = 0.12 * k + (a.t * 9.0).sin() * 0.03 * k;
            twist = 0.10 * (a.t * 24.0).sin() * k;
            brace = 0.05 * k;
        } else {
            let at = clamp(a.t / a.dur, 0.0, 1.0);
            let k = (at * std::f32::consts::PI).sin();
            arm_r = match a.kind {
                0 => 1.95 * k,
                1 => 1.75 * k,
                2 => 2.35 * k,
                _ => 1.45 * k,
            };
            elbow_r = 0.22 + 0.20 * (1.0 - k);
            arm_l = 0.55 * k;
            elbow_l = 0.75 + 0.35 * k;
            leg_l *= 0.30;
            leg_r *= 0.30;
            lean += 0.20 * k;
            twist = 0.16 * k;
            brace = 0.10 * k;
        }
    }
    if p.dodge_t > 0.0 {
        lean = 0.85;
        leg_l = -0.50;
        leg_r = 0.62;
        arm_l = -0.60;
        arm_r = -0.60;
        elbow_l = 0.45;
        elbow_r = 0.45;
        bob = 0.05;
        twist = 0.0;
    }
    if p.rush_t > 0.0 && p.dodge_t <= 0.0 && p.attack.is_none() {
        // Titan Charge: deep forward lean, arms swept back, long driving stride.
        let k = clamp(p.rush_t / 0.60, 0.0, 1.0);
        let cyc = (p.anim_t * 22.0).sin();
        lean = 0.92;
        leg_l = 0.88 + 0.22 * cyc;
        leg_r = -0.82 - 0.22 * cyc;
        arm_l = -0.85 + 0.15 * cyc;
        arm_r = -0.85 - 0.15 * cyc;
        elbow_l = 0.32;
        elbow_r = 0.32;
        bob = 0.08 + 0.04 * (p.anim_t * 44.0).sin();
        twist = 0.16 * cyc;
        brace = 0.10 * k;
    }
    if p.hurt_t > 0.0 {
        lean -= 0.14 * clamp(p.hurt_t / 0.24, 0.0, 1.0);
    }
    let flex = |a: f32| -> f32 { 0.10 + 0.55 * clamp(-a / 0.62, 0.0, 1.0) };

    // Palette from orig.html buildPlayer.
    let tunic = rgba(0x2A3F8A, 1.0);
    let tunic_dark = rgba(0x3D58B4, 1.0);
    let pants = rgba(0x2A2A3A, 1.0);
    let skin = rgba(0xE6BF9A, 1.0);
    let skin_d = rgba(0xC9A07C, 1.0);
    let boot = rgba(0x4A2E1C, 1.0);
    let leather = rgba(0x5A3A20, 1.0);
    let cape = rgba(0xA8201A, 1.0);
    let cape_dark = rgba(0x7C1712, 1.0);
    let gold = rgba(0xE8C040, 1.0);
    let hair = rgba(0x3A2416, 1.0);
    let metal = rgba(0xC8D0DC, 1.0);
    let metal_dark = rgba(0x8E96A6, 1.0);
    let glow_gem = [0.42, 0.85, 1.0, 1.0];

    // ---- cape: three hinged panels that lift with speed and flutter while walking ----
    let lift = 0.16 * move_f + if p.fly { 0.85 } else { 0.0 } + 0.10 * brace + if p.on_ground { 0.0 } else { 0.22 };
    let sway = phase.sin() * 0.10 * walk + (time * 1.6).sin() * 0.05;
    let seg_len = 0.34;
    let mut cp = rig.p([0.0, 1.50 + bob, -0.175 + 0.30 * lean]);
    let mut ld = -u;
    let mut lw = 0.38;
    for k in 0..3 {
        let kf = k as f32;
        let a = lift + sway * (0.55 + 0.35 * kf) + 0.05 * kf;
        let d = (-u * a.cos() - f * a.sin()).norm();
        let q = cp + d * seg_len;
        let w0 = 0.29 + 0.045 * kf;
        let th = d.cross(r).norm();
        let col = if k == 1 { cape } else if k == 2 { cape_dark } else { cape };
        mb.box_axes((cp + q) * 0.5, r * w0, d * (seg_len * 0.5 + 0.025), th * 0.03, col);
        cp = q;
        ld = d;
        lw = w0;
    }
    let lt = ld.cross(r).norm();
    mb.box_axes(cp, r * (lw + 0.015), ld * 0.045, lt * 0.036, gold);
    rig.ell(&mut mb, [0.0, 1.515 + bob, 0.155 + 0.42 * lean], 0.075, 0.075, 0.05, gold);

    // ---- sword on the back: bright edge, dark fuller, gold guard and pommel ----
    let hilt = rig.p([0.36, 2.04 + bob, -0.30]);
    let tip = rig.p([-0.36, 0.76 + bob, -0.33]);
    let sd = (hilt - tip).norm();
    let guard = hilt - sd * 0.36;
    let blade_c = (tip + guard) * 0.5;
    let bl = (guard - tip).len() * 0.5;
    mb.box_axes(blade_c, r * 0.068, sd * bl, f * 0.022, metal_dark);
    mb.box_axes(blade_c + f * 0.016, r * 0.042, sd * (bl * 0.96), f * 0.014, metal);
    mb.box_axes(guard, r * 0.23, sd * 0.045, f * 0.05, gold);
    mb.box_axes(guard + sd * 0.16, sd * 0.14, r * 0.04, f * 0.04, leather);
    mb.ellipsoid(hilt, V3::splat(0.07), 6, 3, gold, 0.0);

    // ---- legs: thigh, knee guard, shin, boot and toe cap ----
    for (sx, hip_a) in [(-1.0f32, leg_l), (1.0, leg_r)] {
        let hip = [sx * 0.165, 0.93 + bob, 0.0];
        let knee = rig.seg(&mut mb, hip, hip_a, 0.42, 0.135, 0.105, pants);
        let kw = rig.p(knee);
        mb.ellipsoid(kw, V3::splat(0.105), 7, 4, pants, 0.0);
        mb.ellipsoid(kw + f * 0.085 + u * 0.01, V3::new(0.085, 0.095, 0.055), 6, 4, metal, 0.0);
        let ankle = rig.seg(&mut mb, knee, hip_a - flex(hip_a), 0.40, 0.105, 0.085, pants);
        let kw2 = rig.p(knee);
        let aw = rig.p(ankle);
        let mid = kw2 + (aw - kw2) * 0.52;
        mb.taper(mid, aw, 0.108, 0.095, 7, boot);
        mb.ellipsoid(mid, V3::new(0.115, 0.058, 0.115), 7, 4, leather, 0.0);
        mb.box_axes(aw - u * 0.045 + f * 0.075, r * 0.112, u * 0.06, f * 0.19, boot);
        mb.box_axes(aw - u * 0.05 + f * 0.235, r * 0.098, u * 0.05, f * 0.055, metal_dark);
    }

    // ---- tunic skirt, gold hem, torso, breastplate, belt and pouch ----
    mb.frustum(rig.p([0.0, 0.735 + bob, 0.06 * lean]), 0.405, 0.275, 0.405, 0.275, 0.05, 10, p.yaw, gold);
    mb.frustum(rig.p([0.0, 0.75 + bob, 0.07 * lean]), 0.395, 0.265, 0.315, 0.20, 0.31, 10, p.yaw, tunic_dark);
    mb.frustum(rig.p([0.0, 0.99 + bob, 0.16 * lean]), 0.30, 0.175, 0.36, 0.205, 0.50, 12, p.yaw, tunic);
    mb.frustum(rig.p([0.0, 0.90 + bob, 0.13 * lean]), 0.325, 0.20, 0.315, 0.19, 0.075, 10, p.yaw, leather);
    mb.frustum(rig.p([0.0, 1.42 + bob, 0.40 * lean]), 0.315, 0.195, 0.24, 0.16, 0.10, 10, p.yaw, gold);
    // breastplate and diamond emblem
    let bc = rig.p([0.0, 1.25 + bob, 0.175 + 0.36 * lean]);
    mb.box_axes(bc, r * 0.24, u * 0.215, f * 0.05, metal);
    mb.box_axes(bc - u * 0.18, r * 0.225, u * 0.03, f * 0.04, metal_dark);
    let em = rig.p([0.0, 1.27 + bob, 0.225 + 0.36 * lean]);
    mb.box_axes(em, (r + u).norm() * 0.055, (u - r).norm() * 0.055, f * 0.028, gold);
    // belt buckle, pouch and back scabbard strap
    let bk = rig.p([0.0, 0.938 + bob, 0.20 + 0.13 * lean]);
    mb.box_axes(bk, (r + u).norm() * 0.05, (u - r).norm() * 0.05, f * 0.026, gold);
    mb.box_axes(rig.p([0.31, 0.85 + bob, 0.08 + 0.1 * lean]), r * 0.065, u * 0.095, f * 0.085, leather);
    mb.box_axes(rig.p([0.0, 1.44 + bob, 0.0 + 0.4 * lean]), r * 0.33, u * 0.028, f * 0.19, leather);

    // ---- arms: pauldrons, sleeve, elbow guard, bracer and glove ----
    let mut hand_r = V3::ZERO;
    for (sx, ang, elbow) in [(-1.0f32, arm_l, elbow_l), (1.0, arm_r, elbow_r)] {
        let sh = [sx * 0.35, 1.43 + bob, 0.44 * lean + sx * twist];
        rig.ell(&mut mb, [sh[0] + sx * 0.03, sh[1] + 0.02, sh[2]], 0.145, 0.105, 0.15, metal);
        rig.ell(&mut mb, [sh[0] + sx * 0.10, sh[1] - 0.10, sh[2]], 0.095, 0.07, 0.115, metal_dark);
        let el = rig.seg(&mut mb, sh, ang, 0.30, 0.105, 0.088, tunic_dark);
        let elw = rig.p(el);
        mb.ellipsoid(elw, V3::splat(0.092), 6, 4, metal_dark, 0.0);
        let wr = rig.seg(&mut mb, el, ang + elbow, 0.28, 0.086, 0.07, tunic_dark);
        let elw2 = rig.p(el);
        let ww = rig.p(wr);
        mb.taper(elw2 + (ww - elw2) * 0.45, ww, 0.092, 0.08, 7, metal);
        mb.ellipsoid(ww, V3::splat(0.085), 6, 4, leather, 0.0);
        if sx > 0.0 {
            hand_r = ww;
        }
    }
    // ---- sword in the right hand while a swing runs: the blade sweeps from up-back to forward-down ----
    if let Some(a) = &p.attack {
        if a.kind != 8 && a.kind != 10 && a.kind != 11 {
        let at = clamp(a.t / a.dur, 0.0, 1.0);
        let k = (at * std::f32::consts::PI).sin();
        let up_dir = (u - f * 0.45 + r * 0.15).norm();
        let down_dir = (f * 0.92 - u * 0.30 + r * 0.12).norm();
        let d = (up_dir * (1.0 - k) + down_dir * k).norm();
        let side = d.cross(r).norm();
        mb.taper(hand_r - d * 0.14, hand_r + d * 0.10, 0.042, 0.046, 6, leather);
        mb.box_axes(hand_r + d * 0.13, r * 0.20, d * 0.04, side * 0.055, gold);
        mb.box_axes(hand_r + d * 0.62, r * 0.075, d * 0.44, side * 0.026, metal_dark);
        mb.box_axes(hand_r + d * 0.62 + side * 0.03, r * 0.030, d * 0.42, side * 0.022, metal);
        mb.ellipsoid(hand_r - d * 0.17, V3::splat(0.062), 6, 3, gold, 0.0);
        }
    }

    // ---- neck, head, hair, circlet and face ----
    rig.tap(&mut mb, [0.0, 1.50 + bob, 0.44 * lean], [0.0, 1.64 + bob, 0.03 + 0.56 * lean], 0.095, 0.085, skin);
    let hc = [0.0, 1.72 + bob, 0.03 + 0.62 * lean];
    let hp = |dx: f32, dy: f32, dz: f32| [hc[0] + dx, hc[1] + dy, hc[2] + dz];
    rig.ell(&mut mb, hc, 0.185, 0.205, 0.185, skin);
    rig.ell(&mut mb, hp(0.0, -0.075, 0.035), 0.145, 0.125, 0.155, skin);
    // hair cap, back mass, side locks and fringe
    rig.ell(&mut mb, hp(0.0, 0.085, -0.035), 0.20, 0.15, 0.20, hair);
    rig.ell(&mut mb, hp(0.0, 0.0, -0.095), 0.185, 0.185, 0.13, hair);
    for sx in [-1.0f32, 1.0] {
        rig.tap(&mut mb, hp(sx * 0.165, 0.045, -0.01), hp(sx * 0.185, -0.17, -0.04), 0.058, 0.028, hair);
        rig.tap(&mut mb, hp(sx * 0.10, 0.13, 0.135), hp(sx * 0.135, 0.03, 0.175), 0.05, 0.022, hair);
    }
    rig.lbox(&mut mb, hp(0.0, 0.125, 0.145), 0.16, 0.045, 0.05, 0.0, hair);
    // circlet and gem
    rig.lbox(&mut mb, hp(0.0, 0.075, 0.158), 0.165, 0.024, 0.032, 0.0, gold);
    for sx in [-1.0f32, 1.0] {
        rig.lbox(&mut mb, hp(sx * 0.178, 0.075, 0.0), 0.028, 0.024, 0.13, 0.0, gold);
        // eyes: white, iris and brow
        rig.lbox(&mut mb, hp(sx * 0.072, 0.008, 0.170), 0.038, 0.030, 0.016, 0.0, [0.95, 0.95, 0.93, 1.0]);
        rig.lbox(&mut mb, hp(sx * 0.070, 0.006, 0.182), 0.023, 0.026, 0.014, 0.0, [0.18, 0.30, 0.52, 1.0]);
        rig.lbox(&mut mb, hp(sx * 0.072, 0.062, 0.176), 0.042, 0.010, 0.018, 0.0, hair);
    }
    let gm = rig.p(hp(0.0, 0.075, 0.195));
    mb.box_axes(gm, (r + u).norm() * 0.034, (u - r).norm() * 0.034, f * 0.018, glow_gem);
    // nose and mouth
    rig.lbox(&mut mb, hp(0.0, -0.022, 0.188), 0.022, 0.045, 0.028, 0.0, skin_d);
    rig.lbox(&mut mb, hp(0.0, -0.088, 0.168), 0.052, 0.013, 0.018, 0.0, [0.62, 0.36, 0.32, 1.0]);
    add_mb(out, mb);
}

fn add_octahedron_glow(_mb: &mut MeshBuilder, _c: V3, _rx: f32, _ry: f32, _rz: f32, _col: [f32; 4]) {
    // Stub: glow accent is cosmetic; keep as no-op to avoid geometry cost.
}

#[allow(dead_code)]
fn _keep_imports(_: Screen) {}

fn build_goblin(out: &mut Vec<WorldVertex>, pos: V3, yaw: f32, kind: u8, flash: f32, anim: f32, windup: f32) {
    let mut mb = MeshBuilder::new();
    mb.set_mat(crate::mesh::MAT_CHAR);
    let brute = kind == 1;
    let shaman = kind == 2;
    let s = if brute { 1.42 } else if shaman { 0.92 } else { 1.0 };
    let rig = Rig::new(pos, yaw, s);
    let (r, f, u) = (rig.r, rig.f, rig.u);
    let bulk = if brute { 1.22 } else if shaman { 0.94 } else { 1.0 };
    let phase = anim * 6.4;
    // ---- pose ----
    let sw = phase.sin() * 0.44;
    let mut leg_l = sw;
    let mut leg_r = -sw;
    let mut arm_l = sw * 0.8 + 0.22;
    let mut arm_r = -sw * 0.8 + 0.28;
    let mut elbow_l = 0.40;
    let mut elbow_r = 0.42;
    let mut lean = 0.20 + (phase * 2.0).sin().abs() * 0.03;
    let mut bob = (phase * 2.0).sin().abs() * 0.035;
    let wind = if windup > 0.0 { 1.0 } else { 0.0 };
    if windup > 0.0 {
        arm_r = 2.45 + (anim * 40.0).sin() * 0.05;
        elbow_r = 0.22;
        arm_l = 0.55;
        elbow_l = 0.75;
        lean = 0.02;
        leg_l = 0.25;
        leg_r = -0.32;
        bob = 0.0;
    }
    let flex = |a: f32| -> f32 { 0.12 + 0.50 * clamp(-a / 0.44, 0.0, 1.0) };

    let dark_skin = if shaman { rgba(0x6E8B45, 1.0) } else if brute { rgba(0x5A6B4C, 1.0) } else { rgba(0x53643B, 1.0) };
    let armor = if shaman { rgba(0x4A2A6A, 1.0) } else if brute { rgba(0x2A3552, 1.0) } else { rgba(0x4A2436, 1.0) };
    let armor_d = if shaman { rgba(0x33204A, 1.0) } else if brute { rgba(0x1D2539, 1.0) } else { rgba(0x321824, 1.0) };
    let leather = rgba(0x33231A, 1.0);
    let bone = rgba(0xD9CFA6, 1.0);
    let iron = rgba(0x59606E, 1.0);
    let iron_d = rgba(0x3C424E, 1.0);
    let metal = lighten(rgba(0xC8D0DC, 1.0), flash * 0.4);
    let gold = lighten(rgba(0xE8C040, 1.0), flash * 0.4);
    let eye = [1.0, 0.38, 0.22, 1.0];
    let skin = lighten(dark_skin, flash * 0.65);
    let skin_d = lighten([dark_skin[0] * 0.78, dark_skin[1] * 0.78, dark_skin[2] * 0.78, 1.0], flash * 0.5);
    let arm = lighten(armor, flash * 0.65);
    let arm_d = lighten(armor_d, flash * 0.55);
    let leather = lighten(leather, flash * 0.65);
    let bone = lighten(bone, flash * 0.5);
    let iron = lighten(iron, flash * 0.55);
    let iron_d = lighten(iron_d, flash * 0.45);

    // ---- legs and clawed feet ----
    for (sx, hip_a) in [(-1.0f32, leg_l), (1.0, leg_r)] {
        let hip = [sx * 0.17, 0.70 + bob, 0.0];
        let knee = rig.seg(&mut mb, hip, hip_a, 0.34, 0.13, 0.11, leather);
        rig.ell(&mut mb, knee, 0.115, 0.10, 0.115, arm);
        let ankle = rig.seg(&mut mb, knee, hip_a - flex(hip_a), 0.32, 0.11, 0.09, leather);
        rig.ell(&mut mb, [ankle[0], 0.045 + bob * 0.3, ankle[2] + 0.07], 0.15, 0.08, 0.21, arm_d);
        for tx in [-0.07f32, 0.0, 0.07] {
            rig.tap(&mut mb, [ankle[0] + tx, 0.045, ankle[2] + 0.20], [ankle[0] + tx * 1.3, 0.02, ankle[2] + 0.30], 0.03, 0.008, bone);
        }
    }

    // ---- torso, chest and belt ----
    mb.frustum(rig.p([0.0, 0.70 + bob, 0.02]), 0.27 * bulk, 0.19 * bulk, 0.34 * bulk, 0.22 * bulk, 0.48, 10, yaw, arm);
    rig.ell(&mut mb, [0.0, 1.14 + bob, 0.10 + 0.25 * lean], 0.30 * bulk, 0.25 * bulk, 0.23 * bulk, arm);
    if brute {
        rig.ell(&mut mb, [0.0, 0.96 + bob, 0.12], 0.37, 0.33, 0.29, arm_d);
        rig.ell(&mut mb, [0.0, 1.00 + bob, 0.34], 0.23, 0.18, 0.07, iron);
    }
    mb.frustum(rig.p([0.0, 0.85 + bob, 0.04]), 0.305 * bulk, 0.21 * bulk, 0.295 * bulk, 0.20 * bulk, 0.075, 10, yaw, leather);
    rig.ell(&mut mb, [0.0, 0.885 + bob, 0.22 * bulk], 0.065, 0.07, 0.04, bone);
    if shaman {
        // ragged robe skirt with a gold hem and a bone necklace
        mb.frustum(rig.p([0.0, 0.02, 0.0]), 0.42, 0.36, 0.28, 0.22, 0.80, 10, yaw, arm);
        mb.frustum(rig.p([0.0, 0.78, 0.02]), 0.295, 0.235, 0.29, 0.23, 0.045, 10, yaw, bone);
        for k in 0..5 {
            let a = -0.6 + k as f32 * 0.30;
            let p0 = [a * 0.42, 1.28 + bob, 0.21 + 0.04 * (k as f32 % 2.0)];
            rig.tap(&mut mb, p0, [p0[0], p0[1] - 0.16, p0[2] + 0.02], 0.028, 0.012, bone);
        }
        // feather mantle
        for sx in [-1.0f32, 1.0] {
            for k in 0..2 {
                let kf = k as f32;
                rig.tap(&mut mb, [sx * 0.30, 1.36 + bob, 0.0], [sx * (0.56 + 0.10 * kf), 1.18 - 0.10 * kf + bob, -0.10 - 0.06 * kf], 0.075, 0.012, if k == 0 { bone } else { arm_d });
            }
        }
    }
    if kind == 0 {
        // raider: leather chest strap and shoulder guard
        rig.ell(&mut mb, [-0.36 * bulk, 1.36 + bob, 0.06], 0.15, 0.09, 0.16, leather);
        for sx in [-0.05f32, 0.05] {
            rig.tap(&mut mb, [-0.39 + sx, 1.42 + bob, 0.04], [-0.44 + sx * 1.6, 1.60 + bob, 0.02], 0.045, 0.008, bone);
        }
    }
    if brute {
        // brute: iron pauldrons with spikes, spiked collar
        for sx in [-1.0f32, 1.0] {
            rig.ell(&mut mb, [sx * 0.46, 1.40 + bob, 0.06], 0.23, 0.16, 0.23, iron);
            rig.ell(&mut mb, [sx * 0.52, 1.30 + bob, 0.06], 0.15, 0.10, 0.17, iron_d);
            for (dx, dz, h) in [(0.0f32, 0.0f32, 0.30f32), (0.10, -0.10, 0.22), (-0.08, 0.10, 0.20)] {
                rig.tap(&mut mb, [sx * (0.44 + dx), 1.50 + bob, 0.06 + dz], [sx * (0.50 + dx * 1.5), 1.50 + h + bob, 0.06 + dz], 0.06, 0.008, iron_d);
            }
        }
        rig.ell(&mut mb, [0.0, 1.40 + bob, 0.08], 0.38, 0.08, 0.28, leather);
        for k in 0..3 {
            let a = -0.6 + k as f32 * 0.6;
            rig.tap(&mut mb, [a, 1.44 + bob, 0.10], [a * 1.2, 1.62 + bob, 0.10], 0.038, 0.008, bone);
        }
    }

    // ---- arms ----
    let mut hands = [[0.0f32; 3]; 2];
    for (i, (sx, ang, elbow)) in [(-1.0f32, arm_l, elbow_l), (1.0, arm_r, elbow_r)].iter().enumerate() {
        let sx = *sx;
        let sh = [sx * 0.36 * bulk, 1.34 + bob, 0.10 + 0.35 * lean];
        if !brute && kind == 0 && sx > 0.0 {
            rig.ell(&mut mb, [sh[0], sh[1] + 0.04, sh[2]], 0.13, 0.085, 0.14, leather);
        }
        let el = rig.seg(&mut mb, sh, *ang, 0.30, if brute { 0.125 } else { 0.10 }, 0.085, arm);
        rig.ell(&mut mb, el, 0.10, 0.095, 0.10, arm_d);
        let wr = rig.seg(&mut mb, el, *ang + *elbow, 0.28, 0.085, 0.07, skin);
        if brute || shaman {
            let ew = rig.p(el);
            let ww = rig.p(wr);
            mb.taper(ew + (ww - ew) * 0.35, ww, 0.098, 0.085, 7, if shaman { leather } else { iron_d });
        }
        rig.ell(&mut mb, wr, 0.095, 0.09, 0.095, skin);
        hands[i] = wr;
    }
    let hand_l = rig.p(hands[0]);
    let hand_r = rig.p(hands[1]);

    // ---- head: jutting jaw, pointed ears, brow, glowing eyes, tusks ----
    let hc = [0.0, 1.55 + bob, 0.20 + 0.50 * lean];
    let hp = |dx: f32, dy: f32, dz: f32| [hc[0] + dx, hc[1] + dy, hc[2] + dz];
    rig.tap(&mut mb, [0.0, 1.26 + bob, 0.10 + 0.3 * lean], [hc[0], hc[1] - 0.12, hc[2] - 0.08], 0.14, 0.12, skin);
    rig.ell(&mut mb, hc, 0.215, 0.195, 0.22, skin);
    rig.lbox(&mut mb, hp(0.0, -0.095, 0.125), 0.155, 0.065, 0.10, 0.0, skin_d);
    rig.lbox(&mut mb, hp(0.0, 0.078, 0.155), 0.19, 0.038, 0.075, 0.0, skin_d);
    for sx in [-1.0f32, 1.0] {
        rig.tap(&mut mb, hp(sx * 0.17, 0.03, -0.02), hp(sx * 0.47, 0.21, -0.10), 0.075, 0.012, skin);
        rig.tap(&mut mb, hp(sx * 0.19, 0.04, 0.0), hp(sx * 0.42, 0.18, -0.08), 0.036, 0.008, skin_d);
        rig.lbox(&mut mb, hp(sx * 0.08, 0.012, 0.205), 0.036, 0.026, 0.020, 0.0, eye);
        rig.lbox(&mut mb, hp(sx * 0.075, 0.012, 0.218), 0.016, 0.014, 0.012, 0.0, [1.0, 0.88, 0.62, 1.0]);
        rig.lbox(&mut mb, hp(sx * 0.075, 0.062, 0.192), 0.055, 0.022, 0.035, 0.0, skin_d);
    }
    rig.ell(&mut mb, hp(0.0, -0.02, 0.235), 0.05, 0.042, 0.06, skin_d);
    let tk = if brute { 0.30 } else { 0.13 };
    for sx in [-1.0f32, 1.0] {
        rig.tap(&mut mb, hp(sx * 0.10, -0.075, 0.19), hp(sx * 0.17, -0.075 + tk, 0.28 + tk * 0.4), 0.042, 0.010, bone);
    }
    if kind == 0 {
        // raider: dark leather hood
        rig.ell(&mut mb, hp(0.0, 0.10, 0.0), 0.24, 0.16, 0.245, leather);
        rig.ell(&mut mb, hp(0.0, 0.02, -0.12), 0.21, 0.18, 0.14, leather);
        rig.lbox(&mut mb, hp(0.0, 0.065, 0.215), 0.17, 0.03, 0.03, 0.0, arm_d);
    } else if brute {
        // brute: iron helm, horns and nose guard
        rig.ell(&mut mb, hp(0.0, 0.115, 0.01), 0.235, 0.15, 0.235, iron);
        rig.lbox(&mut mb, hp(0.0, 0.0, 0.215), 0.03, 0.13, 0.03, 0.0, iron_d);
        for sx in [-1.0f32, 1.0] {
            rig.tap(&mut mb, hp(sx * 0.18, 0.10, 0.0), hp(sx * 0.40, 0.40, 0.06), 0.08, 0.016, iron_d);
            rig.tap(&mut mb, hp(sx * 0.34, 0.32, 0.05), hp(sx * 0.44, 0.52, 0.14), 0.05, 0.010, bone);
        }
    } else {
        // shaman: wide brimmed pointed hat with a gold band and feathers
        mb.frustum(rig.p(hp(0.0, 0.16, 0.0)), 0.43, 0.43, 0.36, 0.36, 0.06, 10, yaw, arm_d);
        mb.frustum(rig.p(hp(0.0, 0.20, 0.0)), 0.33, 0.33, 0.03, 0.03, 0.62, 8, yaw, arm);
        mb.frustum(rig.p(hp(0.0, 0.22, 0.0)), 0.345, 0.345, 0.30, 0.30, 0.085, 10, yaw, bone);
        rig.tap(&mut mb, hp(-0.30, 0.24, 0.0), hp(-0.62, 0.62, -0.06), 0.06, 0.010, bone);
        rig.tap(&mut mb, hp(0.30, 0.24, 0.0), hp(0.62, 0.62, -0.06), 0.06, 0.010, bone);
    }

    // ---- weapons ----
    if shaman {
        // gnarled staff with a purple orb in bone prongs
        let base_p = hand_r - u * 0.95 + f * 0.05;
        let top = hand_r + u * 1.15 + f * 0.16 + r * 0.04;
        mb.taper(base_p, top, 0.048, 0.040, 6, leather);
        mb.taper(top, top + u * 0.10, 0.06, 0.05, 6, bone);
        for k in 0..3 {
            let a = k as f32 * 2.094 + anim;
            let d = r * a.cos() + f * a.sin();
            mb.taper(top + u * 0.12, top + u * 0.30 + d * 0.13, 0.03, 0.008, 5, bone);
        }
        mb.ellipsoid(top + u * 0.25, V3::splat(0.125), 7, 5, lighten(rgba(0x8E58D8, 1.0), flash * 0.5), 0.0);
    } else {
        // club or cleaver follows the right hand swing; the windup raises it overhead
        let dir = if windup > 0.0 {
            (u * 0.85 - f * 0.35 + r * 0.25).norm()
        } else {
            (u * 0.52 + f * 0.58 + r * 0.62).norm()
        };
        let len = (if brute { 1.05 } else { 0.88 }) * s;
        let side = dir.cross(r).norm();
        if brute {
            mb.taper(hand_r - dir * (0.20 * s), hand_r + dir * (len * 0.80), 0.055 * s, 0.10 * s, 7, leather);
            let head_c = hand_r + dir * (len * 0.88);
            mb.ellipsoid(head_c, V3::new(0.24 * s, 0.27 * s, 0.24 * s), 7, 5, iron, 0.0);
            mb.taper(hand_r + dir * (len * 0.74), hand_r + dir * (len * 0.80), 0.13 * s, 0.14 * s, 7, iron_d);
            for k in 0..4 {
                let a = k as f32 * 1.571 + 0.5;
                let off = (r * a.cos() + side * a.sin()) * 0.22 * s;
                mb.taper(head_c + off * 0.8, head_c + off * 1.55, 0.055 * s, 0.012 * s, 5, iron_d);
            }
        } else {
            // raider cleaver: grip, bone guard and a broad steel blade
            mb.taper(hand_r - dir * (0.14 * s), hand_r + dir * (0.10 * s), 0.042 * s, 0.046 * s, 6, leather);
            mb.box_axes(hand_r + dir * (0.12 * s), r * (0.15 * s), dir * (0.03 * s), side * (0.05 * s), bone);
            let bc = hand_r + dir * (0.46 * s);
            mb.box_axes(bc, r * (0.032 * s), dir * (0.33 * s), side * (0.15 * s), iron);
            mb.box_axes(bc + side * (0.13 * s), r * (0.036 * s), dir * (0.31 * s), side * (0.035 * s), iron_d);
            mb.ellipsoid(hand_r + dir * (0.46 * s) + side * (0.15 * s), V3::splat(0.035 * s), 5, 3, metal, 0.0);
        }
        // raider: round wooden shield on the left arm
        if kind == 0 {
            let sc = hand_l + u * 0.06 + f * 0.10 - r * 0.08;
            let n = (f * 0.92 - r * 0.38).norm();
            let up2 = u;
            let side2 = n.cross(up2).norm();
            mb.ellipsoid(sc - n * 0.03, V3::new(0.27 * s, 0.29 * s, 0.04 * s), 8, 4, iron_d, 0.0);
            mb.ellipsoid(sc, V3::new(0.24 * s, 0.26 * s, 0.05 * s), 8, 4, rgba(0x5A3A20, 1.0), yaw);
            mb.ellipsoid(sc + n * 0.05, V3::new(0.07 * s, 0.07 * s, 0.045 * s), 6, 4, gold, 0.0);
            let _ = (side2, wind);
        }
    }
    add_mb(out, mb);
}

fn build_wisp(out: &mut Vec<WorldVertex>, pos: V3, phase: f32, flash: f32, aggro: bool) {
    let mut mb = MeshBuilder::new();
    mb.set_mat(crate::mesh::MAT_CHAR);
    let rig = Rig::new(pos, phase, 1.0);
    let bob = (phase * 2.0).sin() * 0.06;
    let deep = lighten(rgba(0x3C1F6E, 1.0), flash * 0.5);
    let mid = lighten(rgba(0x7846CC, 1.0), flash * 0.5);
    let bright = lighten(rgba(0xC490FF, 1.0), flash * 0.4);
    let eye = [1.0, 0.62, 0.34, 1.0];
    // trailing ghost tail
    for k in 0..3 {
        let kf = k as f32;
        let sway = (phase * 2.4 + kf * 1.3).sin() * 0.10;
        rig.tap(&mut mb, [sway * 0.4, -0.30 + bob, -0.02], [sway * (1.2 + kf * 0.4), -0.66 - kf * 0.10 + bob, -0.08 - kf * 0.05], 0.13 - 0.025 * kf, 0.02, if k == 1 { mid } else { deep });
    }
    // robe-like body that widens to the shoulders
    mb.frustum(rig.p([0.0, -0.38 + bob, 0.0]), 0.07, 0.07, 0.35, 0.32, 0.56, 9, phase, deep);
    rig.ell(&mut mb, [0.0, 0.17 + bob, 0.0], 0.35, 0.33, 0.32, deep);
    rig.ell(&mut mb, [0.0, 0.12 + bob, 0.03], 0.245, 0.24, 0.225, mid);
    rig.ell(&mut mb, [0.0, 0.16 + bob, 0.12], 0.15, 0.15, 0.15, bright);
    // cowl
    rig.ell(&mut mb, [0.0, 0.31 + bob, -0.03], 0.29, 0.19, 0.29, deep);
    rig.ell(&mut mb, [0.0, 0.37 + bob, -0.14], 0.20, 0.13, 0.16, deep);
    // eyes under the cowl
    for sx in [-1.0f32, 1.0] {
        rig.lbox(&mut mb, [sx * 0.12, 0.11 + bob, 0.265], 0.058, 0.052, 0.034, 0.0, eye);
        rig.lbox(&mut mb, [sx * 0.115, 0.11 + bob, 0.288], 0.028, 0.028, 0.018, 0.0, [1.0, 0.92, 0.74, 1.0]);
    }
    // reaching arms and clawed hands
    let reach = if aggro { 0.26 } else { 0.06 };
    for sx in [-1.0f32, 1.0] {
        let sh = [sx * 0.30, 0.22 + bob, 0.05];
        let hd = [sx * (0.52 + reach * 0.5), 0.0 + bob + (if aggro { 0.10 } else { 0.0 }), 0.30 + reach];
        rig.tap(&mut mb, sh, hd, 0.11, 0.055, deep);
        rig.ell(&mut mb, hd, 0.085, 0.075, 0.09, mid);
        for k in 0..3 {
            let a = -0.35 + k as f32 * 0.35;
            rig.tap(&mut mb, hd, [hd[0] + sx * 0.03 + a * 0.05, hd[1] - 0.03, hd[2] + 0.14 + a * 0.04], 0.028, 0.008, bright);
        }
    }
    // crystal crown shards
    for k in 0..3 {
        let a = k as f32 * 2.094 + phase * 0.4;
        let bx = a.cos() * 0.15;
        let bz = a.sin() * 0.15 - 0.02;
        rig.tap(&mut mb, [bx, 0.40 + bob, bz], [bx * 1.3, 0.64 + bob + 0.03 * (k % 2) as f32, bz * 1.3], 0.055, 0.010, lighten(rgba(0xC8A0FF, 1.0), flash * 0.3));
    }
    add_mb(out, mb);
    // orbiting shards
    for k in 0..3 {
        let a = phase * (if aggro { 2.4 } else { 1.2 }) + k as f32 * 2.094;
        let p = pos + V3::new(a.cos() * 0.80, (a * 1.3).sin() * 0.30, a.sin() * 0.80);
        add_octahedron(out, p, 0.12, 0.18, 0.12, [0.72, 0.48, 1.0, 0.95]);
    }
}

fn build_npc(out: &mut Vec<WorldVertex>, pos: V3, yaw: f32, time: f32, marker: bool) {
    let mut mb = MeshBuilder::new();
    mb.set_mat(crate::mesh::MAT_CHAR);
    let rig = Rig::new(pos, yaw, 1.0);
    let (r, f, u) = (rig.r, rig.f, rig.u);
    let breathe = (time * 1.3).sin() * 0.012;
    let robe = rgba(0x443575, 1.0);
    let robe_dark = rgba(0x2C2352, 1.0);
    let trim = rgba(0xE4B95A, 1.0);
    let skin = rgba(0xE3B58B, 1.0);
    let beard = rgba(0xECE8E0, 1.0);
    // robe with a soft flare, trim band and mantle
    mb.frustum(pos, 0.46, 0.42, 0.27, 0.24, 1.15, 12, yaw, robe);
    mb.frustum(pos + u * 0.96, 0.30, 0.27, 0.295, 0.265, 0.06, 12, yaw, trim);
    rig.ell(&mut mb, [0.0, 1.22 + breathe, 0.0], 0.31, 0.34, 0.25, robe_dark);
    rig.ell(&mut mb, [0.0, 1.40 + breathe, 0.0], 0.36, 0.11, 0.28, robe);
    // folded arms with wide sleeves
    for sx in [-1.0f32, 1.0] {
        rig.tap(&mut mb, [sx * 0.30, 1.36 + breathe, 0.02], [sx * 0.06, 1.17 + breathe, 0.26], 0.115, 0.095, robe_dark);
        rig.ell(&mut mb, [sx * 0.04, 1.16 + breathe, 0.29], 0.075, 0.07, 0.075, skin);
    }
    // head, hood, beard
    let hc = [0.0, 1.76 + breathe, 0.03];
    rig.ell(&mut mb, hc, 0.185, 0.21, 0.19, skin);
    rig.ell(&mut mb, [0.0, 1.87 + breathe, -0.05], 0.235, 0.17, 0.23, robe);
    rig.ell(&mut mb, [0.0, 2.00 + breathe, -0.10], 0.15, 0.13, 0.14, robe);
    rig.ell(&mut mb, [0.0, 1.55 + breathe, 0.13], 0.15, 0.24, 0.12, beard);
    rig.tap(&mut mb, [0.0, 1.42 + breathe, 0.13], [0.0, 1.20 + breathe, 0.17], 0.09, 0.02, beard);
    for sx in [-1.0f32, 1.0] {
        rig.lbox(&mut mb, [sx * 0.07, 1.78 + breathe, 0.185], 0.026, 0.022, 0.02, 0.0, [0.12, 0.10, 0.14, 1.0]);
        rig.lbox(&mut mb, [sx * 0.07, 1.835 + breathe, 0.175], 0.045, 0.014, 0.02, 0.0, beard);
    }
    rig.lbox(&mut mb, [0.0, 1.74 + breathe, 0.19], 0.022, 0.03, 0.03, 0.0, [0.80, 0.62, 0.48, 1.0]);
    // staff with a crystal in a gold cage
    let sp = rig.p([0.48, 0.0, 0.18]);
    let stop = sp + u * 2.25 + r * 0.06;
    mb.taper(sp, stop, 0.05, 0.04, 7, rgba(0x5B3E28, 1.0));
    mb.taper(stop, stop + u * 0.10, 0.075, 0.05, 7, trim);
    add_mb(out, mb);
    add_octahedron(out, stop + u * 0.26, 0.12, 0.22, 0.12, trim);
    add_octahedron(out, stop + u * 0.26, 0.055, 0.12, 0.055, [1.0, 1.0, 0.86, 1.0]);
    if marker {
        let p = pos + u * (2.85 + (time * 2.2).sin() * 0.10) + f * 0.0;
        add_octahedron(out, p, 0.15, 0.30, 0.15, [1.0, 0.82, 0.30, 1.0]);
        add_octahedron(out, p, 0.065, 0.14, 0.065, [1.0, 1.0, 0.86, 1.0]);
    }
}

/// Wild mobs from the HTML SPECIES registry, built from low-poly parts per body plan with a shared
/// walk / swim / flap cycle, layered bodies and accent colours.
fn build_mob(out: &mut Vec<WorldVertex>, m: &mobs::Mob, flash: f32, scale: f32) {
    let sp = m.sp();
    let mut mb = MeshBuilder::new();
    let rig = Rig::new(m.pos, m.yaw, scale);
    let ph = m.phase;
    let moving = m.alive && m.st != mobs::ST_WANDER;
    let c1 = lighten([sp.c1[0], sp.c1[1], sp.c1[2], 1.0], flash * 0.6);
    let c2 = lighten([sp.c2[0], sp.c2[1], sp.c2[2], 1.0], flash * 0.6);
    let dk = lighten([sp.c1[0] * 0.55, sp.c1[1] * 0.55, sp.c1[2] * 0.55, 1.0], flash * 0.4);
    let eye = if sp.beh == mobs::AGGRO { [1.0, 0.62, 0.22, 1.0] } else { [0.04, 0.04, 0.05, 1.0] };
    let breathe = (ph * 1.8).sin();
    match sp.plan {
        "quad" => {
            let l = if sp.long { 1.18 } else { 1.0 };
            let fat = if sp.fat { 1.22 } else { 1.0 };
            let lz = if sp.lizard { 1.18 } else { 1.0 };
            let bob = if moving { (ph * 16.0).sin().abs() * 0.022 } else { breathe * 0.010 };
            let hb = if moving { (ph * 8.0 + 0.8).sin() * 0.03 } else { (ph * 1.3).sin() * 0.012 };
            let step = if moving { ph * 8.0 } else { 0.0 };
            let top = 0.74 * l + bob;
            // barrel, chest, haunch and pale belly
            rig.ell(&mut mb, [0.0, top, 0.0], 0.39 * fat, 0.37 * fat, 0.60 * l * lz, c1);
            rig.ell(&mut mb, [0.0, top, 0.40 * l * lz], 0.33 * fat, 0.34 * fat, 0.34 * l * lz, c1);
            rig.ell(&mut mb, [0.0, top + 0.02, -0.40 * l * lz], 0.36 * fat, 0.36 * fat, 0.34 * l * lz, c1);
            rig.ell(&mut mb, [0.0, top - 0.15, 0.02], 0.29 * fat, 0.24 * fat, 0.48 * l * lz, c2);
            if sp.fluff {
                for i in 0..10 {
                    let a = i as f32 * 2.1;
                    let fx = (a.cos() * 0.30 * fat).clamp(-0.34, 0.34);
                    let fz = ((i as f32 / 9.0) - 0.5) * 1.05 * l;
                    rig.ell(&mut mb, [fx, top + 0.22 + (a * 1.7).sin() * 0.06, fz], 0.25, 0.22, 0.24, lighten(c1, 0.04 + 0.03 * (i % 2) as f32));
                }
                rig.ell(&mut mb, [0.0, top + 0.26, 0.0], 0.36, 0.22, 0.55, lighten(c1, 0.03));
            }
            if sp.lizard {
                for i in 0..5 {
                    let z = 0.42 - i as f32 * 0.24;
                    rig.tap(&mut mb, [0.0, top + 0.30, z], [0.0, top + 0.44 - i as f32 * 0.02, z - 0.10], 0.055, 0.008, c2);
                }
            }
            // neck and head
            let hc = [0.0, 1.02 * l + bob + hb, 0.92 * l * lz];
            rig.tap(&mut mb, [0.0, top + 0.16, 0.52 * l * lz], [hc[0], hc[1] - 0.06, hc[2] - 0.10], 0.21 * fat, 0.15, c1);
            let hw = 0.235 * fat.min(1.12);
            rig.ell(&mut mb, hc, hw, 0.235, 0.26 * l, c1);
            let sn = if sp.lizard { 0.38 } else { 0.30 };
            rig.ell(&mut mb, [0.0, hc[1] - 0.075 * l, hc[2] + sn * lz], 0.13 * fat.min(1.1), 0.11, 0.19 * lz, if sp.lizard { c1 } else { c2 });
            if !sp.lizard {
                rig.ell(&mut mb, [0.0, hc[1] - 0.055 * l, hc[2] + (sn + 0.16) * lz], 0.065, 0.06, 0.06, dk);
            }
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [sx * 0.135 * fat.min(1.1), hc[1] + 0.055 * l, hc[2] + 0.15 * lz], 0.045, 0.045, 0.045, eye);
                rig.ell(&mut mb, [sx * 0.14, hc[1] + 0.115 * l, hc[2] + 0.12 * lz], 0.06, 0.03, 0.05, dk);
            }
            // ears
            if sp.ears == 2 {
                for sx in [-1.0f32, 1.0] {
                    rig.tap(&mut mb, [sx * 0.11, hc[1] + 0.16 * l, hc[2] - 0.03], [sx * 0.16, hc[1] + 0.62 * l, hc[2] - 0.10], 0.07, 0.02, c1);
                    rig.tap(&mut mb, [sx * 0.105, hc[1] + 0.20 * l, hc[2] + 0.015], [sx * 0.145, hc[1] + 0.52 * l, hc[2] - 0.055], 0.035, 0.01, c2);
                }
            } else if sp.ears > 0 {
                for sx in [-1.0f32, 1.0] {
                    let tip = if sp.long || sp.horn == 1 || sp.name.contains("Wolf") || sp.name.contains("Fox") { 0.34 } else { 0.24 };
                    rig.tap(&mut mb, [sx * 0.13, hc[1] + 0.17 * l, hc[2] - 0.04], [sx * (0.13 + tip * 0.35), hc[1] + 0.17 * l + tip, hc[2] - 0.07], 0.075, 0.012, c1);
                    rig.tap(&mut mb, [sx * 0.13, hc[1] + 0.20 * l, hc[2] + 0.0], [sx * (0.13 + tip * 0.25), hc[1] + 0.17 * l + tip * 0.78, hc[2] - 0.035], 0.035, 0.008, c2);
                }
            }
            // horns and antlers
            match sp.horn {
                1 => {
                    for sx in [-1.0f32, 1.0] {
                        let a0 = [sx * 0.11, hc[1] + 0.18 * l, hc[2] - 0.05];
                        let a1 = [sx * 0.28, hc[1] + 0.52 * l, hc[2] - 0.14];
                        let a2 = [sx * 0.26, hc[1] + 0.82 * l, hc[2] - 0.02];
                        rig.tap(&mut mb, a0, a1, 0.045, 0.03, c2);
                        rig.tap(&mut mb, a1, a2, 0.032, 0.012, c2);
                        rig.tap(&mut mb, a1, [sx * 0.46, hc[1] + 0.66 * l, hc[2] - 0.10], 0.026, 0.010, c2);
                        rig.tap(&mut mb, a2, [sx * 0.36, hc[1] + 0.96 * l, hc[2] + 0.06], 0.022, 0.008, c2);
                    }
                }
                2 | 3 | 5 => {
                    let up = if sp.horn == 3 { 0.56 } else if sp.horn == 5 { 0.40 } else { 0.42 };
                    let curl = if sp.horn == 5 { 0.42 } else { 0.16 };
                    for sx in [-1.0f32, 1.0] {
                        let a0 = [sx * 0.12, hc[1] + 0.17 * l, hc[2] - 0.02];
                        let a1 = [sx * 0.30, hc[1] + 0.17 * l + up * 0.55, hc[2] - 0.16];
                        let a2 = [sx * 0.34, hc[1] + 0.17 * l + up, hc[2] - 0.02 + curl];
                        rig.tap(&mut mb, a0, a1, 0.075, 0.055, c2);
                        rig.tap(&mut mb, a1, a2, 0.055, 0.016, c2);
                    }
                }
                4 => {
                    rig.tap(&mut mb, [0.0, hc[1] + 0.14 * l, hc[2] + 0.10], [0.0, hc[1] + 0.46 * l, hc[2] + 0.42], 0.13, 0.02, c2);
                    rig.tap(&mut mb, [0.0, hc[1] + 0.12 * l, hc[2] + 0.06], [0.0, hc[1] + 0.24 * l, hc[2] + 0.22], 0.13, 0.09, dk);
                }
                _ => {}
            }
            if sp.tusk {
                for sx in [-1.0f32, 1.0] {
                    rig.tap(&mut mb, [sx * 0.09, hc[1] - 0.10 * l, hc[2] + sn * lz - 0.02], [sx * 0.17, hc[1] + 0.12 * l, hc[2] + (sn + 0.16) * lz], 0.036, 0.008, [0.94, 0.90, 0.78, 1.0]);
                }
            }
            // four jointed legs with a diagonal gait
            let leg_h = 0.72 * l;
            let pi = std::f32::consts::PI;
            for (sx, lz_pos, ph0) in [(-1.0f32, 0.42f32, 0.0f32), (1.0, 0.42, pi), (-1.0, -0.44, pi), (1.0, -0.44, 0.0)] {
                let front = lz_pos > 0.0;
                let a = if moving { (step + ph0).sin() * 0.42 } else { 0.0 };
                let fl = 0.10 + 0.55 * clamp(-a / 0.42, 0.0, 1.0);
                let hip = [sx * 0.24 * fat, leg_h + bob, lz_pos * l];
                let r_up = (if front { 0.10 } else { 0.125 }) * fat;
                let knee = rig.seg(&mut mb, hip, a, 0.33 * l, r_up, r_up * 0.78, c1);
                let ankle = rig.seg(&mut mb, knee, a - fl, 0.31 * l, r_up * 0.78, r_up * 0.62, c1);
                rig.ell(&mut mb, [ankle[0], ankle[1] - 0.045, ankle[2] + 0.035], r_up * 1.05, 0.065, r_up * 1.3, dk);
            }
            // tail: three tapering segments with a wave
            if sp.tail > 0.0 {
                let tl = sp.tail;
                let wag = if moving { (ph * 5.0).sin() * 0.20 } else { (ph * 1.2).sin() * 0.08 };
                let rise = if sp.lizard { 0.05 } else if tl > 0.5 { 0.62 } else { 0.42 };
                let seg_l = 0.30 * tl;
                let r0 = if sp.lizard { 0.11 } else if tl > 0.5 { 0.13 } else { 0.075 };
                let mut prev = [0.0, top + 0.04, -0.56 * l * lz];
                for k in 0..3 {
                    let t = (k + 1) as f32 / 3.0;
                    let a = rise * (1.0 - 0.30 * t);
                    let next = [wag * t * 1.5, prev[1] + a.sin() * seg_l, prev[2] - a.cos() * seg_l];
                    let rr = r0 * (1.0 - 0.22 * k as f32);
                    rig.tap(&mut mb, prev, next, rr, rr * 0.78, if tl > 0.5 && k == 2 { c2 } else { c1 });
                    prev = next;
                }
                if tl > 0.5 {
                    rig.ell(&mut mb, prev, r0 * 0.55, r0 * 0.55, r0 * 0.65, c2);
                } else if sp.lizard {
                    rig.ell(&mut mb, prev, r0 * 0.42, r0 * 0.42, r0 * 0.6, c1);
                }
            }
        }
        "bird" => {
            let big = if sp.long { 1.25 } else { 1.0 };
            let flap = (ph * if sp.glide { 4.6 } else { 7.0 }).sin() * if sp.glide { 0.22 } else { 0.48 };
            let bob = -flap * 0.06;
            rig.ell(&mut mb, [0.0, bob, 0.0], 0.20, 0.17, 0.33, c1);
            rig.ell(&mut mb, [0.0, bob - 0.05, 0.14], 0.17, 0.15, 0.20, c2);
            // tail fan
            for k in [-1.0f32, 0.0, 1.0] {
                rig.lbox(&mut mb, [k * 0.09, bob + 0.01, -0.40], 0.07, 0.02, 0.20, 0.12, if k == 0.0 { c1 } else { c2 });
            }
            // wings: inner and outer panels raised by the flap
            for sx in [-1.0f32, 1.0] {
                rig.wing(&mut mb, [sx * (0.17 + 0.19 * big), bob + 0.05 + flap * 0.20, 0.0], sx, 0.21 * big, 0.03, 0.25, flap, c1);
                rig.wing(&mut mb, [sx * (0.17 + 0.58 * big), bob + 0.05 + flap * 0.58, -0.10], sx, 0.24 * big, 0.025, 0.18, flap, c2);
            }
            if sp.long {
                // crane: long neck, long beak and trailing legs
                let hc = [0.0, bob + 0.40, 0.44];
                rig.tap(&mut mb, [0.0, bob + 0.06, 0.26], hc, 0.07, 0.052, c1);
                rig.ell(&mut mb, hc, 0.095, 0.095, 0.115, c1);
                rig.tap(&mut mb, [0.0, hc[1] - 0.01, hc[2] + 0.07], [0.0, hc[1] - 0.05, hc[2] + 0.42], 0.045, 0.006, [1.0, 0.72, 0.22, 1.0]);
                for sx in [-1.0f32, 1.0] {
                    rig.ell(&mut mb, [sx * 0.055, hc[1] + 0.02, hc[2] + 0.06], 0.022, 0.022, 0.022, [1.0, 0.85, 0.2, 1.0]);
                    rig.tap(&mut mb, [sx * 0.07, bob - 0.13, -0.02], [sx * 0.08, bob - 0.40, -0.62], 0.022, 0.014, c2);
                }
            } else if sp.owl {
                let hc = [0.0, bob + 0.13, 0.30];
                rig.ell(&mut mb, hc, 0.165, 0.155, 0.15, c1);
                rig.ell(&mut mb, [0.0, hc[1], hc[2] + 0.085], 0.125, 0.115, 0.06, c2);
                for sx in [-1.0f32, 1.0] {
                    rig.ell(&mut mb, [sx * 0.06, hc[1] + 0.015, hc[2] + 0.13], 0.048, 0.048, 0.025, [1.0, 0.82, 0.16, 1.0]);
                    rig.ell(&mut mb, [sx * 0.06, hc[1] + 0.015, hc[2] + 0.148], 0.022, 0.024, 0.012, [0.05, 0.04, 0.04, 1.0]);
                    rig.tap(&mut mb, [sx * 0.10, hc[1] + 0.13, hc[2] - 0.02], [sx * 0.17, hc[1] + 0.27, hc[2] - 0.04], 0.045, 0.01, c1);
                }
                rig.tap(&mut mb, [0.0, hc[1] - 0.02, hc[2] + 0.12], [0.0, hc[1] - 0.11, hc[2] + 0.17], 0.035, 0.006, [1.0, 0.74, 0.2, 1.0]);
            } else {
                let hc = [0.0, bob + 0.12, 0.30];
                rig.ell(&mut mb, hc, 0.125, 0.12, 0.13, c1);
                let bl = if sp.beak { 0.26 } else { 0.15 };
                rig.tap(&mut mb, [0.0, hc[1] - 0.01, hc[2] + 0.09], [0.0, hc[1] - 0.05 - if sp.beak { 0.05 } else { 0.0 }, hc[2] + 0.09 + bl], 0.042, 0.005, [0.98, 0.74, 0.24, 1.0]);
                for sx in [-1.0f32, 1.0] {
                    rig.ell(&mut mb, [sx * 0.075, hc[1] + 0.025, hc[2] + 0.075], 0.022, 0.024, 0.022, [0.04, 0.04, 0.05, 1.0]);
                }
                if sp.name == "Night Crow" {
                    rig.tap(&mut mb, [0.0, hc[1] + 0.10, hc[2] - 0.02], [0.0, hc[1] + 0.18, hc[2] - 0.14], 0.05, 0.01, c2);
                }
            }
        }
        "bat" => {
            let flap = (ph * 9.0).sin() * 0.55;
            rig.ell(&mut mb, [0.0, 0.0, 0.0], 0.15, 0.15, 0.21, c1);
            rig.ell(&mut mb, [0.0, 0.0, 0.13], 0.12, 0.12, 0.13, c2);
            rig.ell(&mut mb, [0.0, 0.08, 0.24], 0.10, 0.10, 0.11, c1);
            rig.lbox(&mut mb, [0.0, -0.01, -0.32], 0.08, 0.02, 0.13, 0.0, dk);
            for sx in [-1.0f32, 1.0] {
                rig.tap(&mut mb, [sx * 0.06, 0.15, 0.25], [sx * 0.16, 0.34, 0.20], 0.045, 0.008, c1);
                rig.ell(&mut mb, [sx * 0.045, 0.09, 0.33], 0.028, 0.028, 0.028, [1.0, 0.3, 0.22, 1.0]);
                rig.wing(&mut mb, [sx * 0.42, 0.06 + flap * 0.37, -0.02], sx, 0.30, 0.03, 0.24, flap, c1);
                rig.wing(&mut mb, [sx * 0.86, 0.04 + flap * 0.80, -0.14], sx, 0.20, 0.025, 0.16, flap * 1.1, c2);
                rig.tap(&mut mb, [sx * 0.04, -0.10, 0.05], [sx * 0.07, -0.22, 0.10], 0.022, 0.008, dk);
            }
        }
        "butterfly" => {
            let flap = (ph * 14.0).sin() * 0.55;
            rig.tap(&mut mb, [0.0, 0.0, 0.20], [0.0, 0.0, -0.24], 0.035, 0.025, [0.12, 0.09, 0.07, 1.0]);
            rig.ell(&mut mb, [0.0, 0.0, 0.22], 0.055, 0.055, 0.055, [0.12, 0.09, 0.07, 1.0]);
            for sx in [-1.0f32, 1.0] {
                rig.tap(&mut mb, [sx * 0.03, 0.03, 0.25], [sx * 0.16, 0.16, 0.40], 0.012, 0.004, [0.1, 0.08, 0.06, 1.0]);
                rig.wing(&mut mb, [sx * 0.33, 0.03 + flap * 0.28, 0.08], sx, 0.32, 0.02, 0.21, flap, c1);
                rig.wing(&mut mb, [sx * 0.20, 0.02 + flap * 0.24, -0.22], sx, 0.20, 0.02, 0.18, flap, c2);
                rig.ell(&mut mb, [sx * 0.36, 0.035 + flap * 0.33, 0.10], 0.075, 0.012, 0.075, lighten(c2, 0.4));
            }
        }
        "dragonfly" => {
            let flap = (ph * 18.0).sin() * 0.55;
            let wag = (ph * 4.0).sin() * 0.06;
            rig.ell(&mut mb, [0.0, 0.0, 0.58], 0.085, 0.085, 0.10, c2);
            rig.ell(&mut mb, [0.0, 0.02, 0.66], 0.07, 0.07, 0.07, [0.12, 0.35, 0.38, 1.0]);
            let mut prev = [0.0, 0.0, 0.50];
            for k in 0..5 {
                let t = (k + 1) as f32 / 5.0;
                let next = [wag * t * 2.0, 0.02 * t, 0.50 - t * 1.15];
                rig.tap(&mut mb, prev, next, 0.045 * (1.0 - 0.12 * k as f32), 0.045 * (1.0 - 0.12 * (k + 1) as f32), if k % 2 == 0 { c1 } else { c2 });
                prev = next;
            }
            for sx in [-1.0f32, 1.0] {
                for z in [0.20f32, 0.02] {
                    rig.wing(&mut mb, [sx * 0.36, 0.04 + flap * 0.20, z], sx, 0.36, 0.016, 0.085, flap, lighten(c2, 0.3));
                }
            }
        }
        "wisp" => {
            let fl = (ph * 10.0).sin() * 0.5;
            let bob = (ph * 2.2).sin() * 0.08;
            rig.ell(&mut mb, [0.0, bob, 0.0], 0.16, 0.15, 0.18, c1);
            rig.ell(&mut mb, [0.0, bob + 0.02, 0.10], 0.10, 0.10, 0.10, c2);
            for sx in [-1.0f32, 1.0] {
                rig.wing(&mut mb, [sx * 0.22, bob + 0.10 + fl * 0.12, -0.02], sx, 0.18, 0.015, 0.11, fl, [c2[0], c2[1], c2[2], 1.0]);
            }
            rig.ell(&mut mb, [0.0, bob - 0.14, -0.10], 0.10, 0.10, 0.12, lighten(c2, 0.2));
        }
        "whale" => {
            let flap = (ph * 1.6).sin() * 0.30;
            let bob = (ph * 0.9).sin() * 0.06;
            rig.ell(&mut mb, [0.0, bob, 0.0], 0.46, 0.42, 1.15, c1);
            rig.ell(&mut mb, [0.0, bob - 0.20, 0.10], 0.40, 0.24, 0.95, c2);
            rig.ell(&mut mb, [0.0, bob + 0.06, 0.72], 0.40, 0.36, 0.55, c1);
            rig.ell(&mut mb, [0.0, bob - 0.06, 1.05], 0.34, 0.20, 0.34, c2);
            rig.tap(&mut mb, [0.0, bob + 0.36, -0.28], [0.0, bob + 0.78, -0.58], 0.12, 0.02, c2);
            for i in 0..4 {
                let z = 0.30 - i as f32 * 0.38;
                rig.tap(&mut mb, [0.0, bob + 0.38, z], [0.0, bob + 0.58 - i as f32 * 0.03, z - 0.08], 0.06, 0.01, c2);
            }
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [sx * 0.28, bob + 0.14, 0.86], 0.055, 0.055, 0.06, [0.06, 0.06, 0.08, 1.0]);
                rig.wing(&mut mb, [sx * 0.78, bob - 0.18 + flap * 0.20, 0.22], sx, 0.46, 0.05, 0.24, -0.35 + flap * 0.5, c1);
                rig.wing(&mut mb, [sx * 0.36, bob, -1.30 - flap * 0.1], sx, 0.34, 0.045, 0.30, 0.25 + flap * 0.4, c2);
            }
        }
        "wyvern" => {
            let flap = (ph * 6.0).sin() * 0.55;
            let bob = (ph * 1.8).sin() * 0.03;
            rig.ell(&mut mb, [0.0, bob, 0.0], 0.26, 0.25, 0.50, c1);
            rig.ell(&mut mb, [0.0, bob - 0.08, 0.16], 0.21, 0.20, 0.32, c2);
            let hc = [0.0, bob + 0.20, 0.66];
            rig.tap(&mut mb, [0.0, bob + 0.10, 0.36], hc, 0.17, 0.13, c1);
            rig.ell(&mut mb, hc, 0.17, 0.16, 0.20, c1);
            rig.tap(&mut mb, [0.0, hc[1] - 0.02, hc[2] + 0.12], [0.0, hc[1] - 0.07, hc[2] + 0.42], 0.105, 0.03, c2);
            rig.ell(&mut mb, [0.0, hc[1] - 0.13, hc[2] + 0.26], 0.08, 0.05, 0.18, dk);
            // tail with a spade tip
            let wag = (ph * 3.0).sin() * 0.06;
            let mut prev = [0.0, bob, -0.44];
            for k in 0..4 {
                let t = (k + 1) as f32 / 4.0;
                let next = [wag * t * 2.0, bob - 0.02 * t, -0.44 - t * 0.98];
                rig.tap(&mut mb, prev, next, 0.12 * (1.0 - 0.14 * k as f32), 0.12 * (1.0 - 0.14 * (k + 1) as f32), c1);
                prev = next;
            }
            rig.ell(&mut mb, [prev[0], prev[1], prev[2] - 0.08], 0.12, 0.05, 0.18, c2);
            for sx in [-1.0f32, 1.0] {
                rig.tap(&mut mb, [sx * 0.10, hc[1] + 0.10, hc[2] - 0.04], [sx * 0.24, hc[1] + 0.36, hc[2] - 0.24], 0.055, 0.012, c2);
                rig.ell(&mut mb, [sx * 0.09, hc[1] + 0.05, hc[2] + 0.13], 0.035, 0.035, 0.035, [1.0, 0.86, 0.24, 1.0]);
                rig.wing(&mut mb, [sx * 0.62, bob + 0.20 + flap * 0.34, -0.06], sx, 0.42, 0.05, 0.36, flap, c1);
                rig.wing(&mut mb, [sx * 1.20, bob + 0.12 + flap * 0.95, -0.28], sx, 0.46, 0.04, 0.26, flap * 1.15, c2);
                rig.tap(&mut mb, [sx * 0.17, bob - 0.16, -0.06], [sx * 0.22, bob - 0.38, 0.10], 0.075, 0.05, c1);
                rig.tap(&mut mb, [sx * 0.22, bob - 0.38, 0.10], [sx * 0.22, bob - 0.48, 0.26], 0.05, 0.03, dk);
            }
        }
        "ray" => {
            let flap = (ph * 2.6).sin() * 0.55;
            let bob = (ph * 1.2).sin() * 0.05;
            rig.ell(&mut mb, [0.0, bob, 0.0], 0.32, 0.11, 0.40, c1);
            rig.ell(&mut mb, [0.0, bob - 0.06, 0.02], 0.26, 0.07, 0.34, c2);
            let wag = (ph * 3.2).sin() * 0.10;
            let mut prev = [0.0, bob - 0.02, -0.34];
            for k in 0..4 {
                let t = (k + 1) as f32 / 4.0;
                let next = [wag * t * 2.0, prev[1] - 0.02 * t, -0.34 - t * 1.15];
                rig.tap(&mut mb, prev, next, 0.042 * (1.0 - 0.15 * k as f32), 0.042 * (1.0 - 0.15 * (k + 1) as f32), dk);
                prev = next;
            }
            for sx in [-1.0f32, 1.0] {
                rig.wing(&mut mb, [sx * 0.54, bob + flap * 0.26, -0.06], sx, 0.44, 0.035, 0.40, flap * 0.85, c1);
                rig.wing(&mut mb, [sx * 0.94, bob + flap * 0.72, -0.14], sx, 0.26, 0.03, 0.24, flap, if sp.small { c2 } else { c1 });
                rig.ell(&mut mb, [sx * 0.10, bob + 0.09, 0.34], 0.04, 0.04, 0.04, [0.05, 0.05, 0.07, 1.0]);
                rig.tap(&mut mb, [sx * 0.13, bob - 0.02, 0.34], [sx * 0.18, bob - 0.05, 0.56], 0.07, 0.02, c2);
            }
        }
        "jelly" => {
            let bob = (ph * 1.4).sin() * 0.10;
            if sp.squid {
                // lantern squid: long mantle, top fin, glowing lantern, short arms
                rig.ell(&mut mb, [0.0, 0.22 + bob, -0.10], 0.34, 0.62, 0.40, c1);
                rig.ell(&mut mb, [0.0, 0.26 + bob, 0.02], 0.26, 0.46, 0.30, c2);
                rig.ell(&mut mb, [0.0, 0.52 + bob, -0.34], 0.22, 0.14, 0.16, c2);
                rig.ell(&mut mb, [0.30, 0.30 + bob, 0.0], 0.05, 0.05, 0.05, [1.0, 1.0, 0.8, 1.0]);
                for i in 0..6 {
                    let a = i as f32 / 6.0 * std::f32::consts::TAU;
                    let wob = (ph * 2.4 + i as f32).sin() * 0.14;
                    rig.tap(&mut mb, [a.cos() * 0.16, 0.05 + bob, a.sin() * 0.16 - 0.10], [a.cos() * (0.22 + wob), -0.42 + bob, a.sin() * (0.22 + wob) - 0.06], 0.035, 0.012, c2);
                }
            } else {
                let pulse = 1.0 + (ph * 2.2).sin() * 0.08;
                rig.ell(&mut mb, [0.0, 0.24 + bob, 0.0], 0.48 * pulse, 0.38, 0.48 * pulse, c1);
                rig.ell(&mut mb, [0.0, 0.28 + bob, 0.0], 0.34 * pulse, 0.28, 0.34 * pulse, c2);
                rig.ell(&mut mb, [0.0, 0.05 + bob, 0.0], 0.44 * pulse, 0.06, 0.44 * pulse, c2);
                for i in 0..8 {
                    let a = i as f32 / 8.0 * std::f32::consts::TAU;
                    let len = 0.95 + (i % 2) as f32 * 0.45;
                    let wob = (ph * 2.0 + i as f32).sin() * 0.16;
                    let top = [a.cos() * 0.26, 0.02 + bob, a.sin() * 0.26];
                    let mid = [a.cos() * (0.28 + wob * 0.5), -0.42 + bob, a.sin() * (0.28 + wob * 0.5)];
                    let bot = [a.cos() * (0.26 + wob), -0.42 - len * 0.55 + bob, a.sin() * (0.26 + wob)];
                    rig.tap(&mut mb, top, mid, 0.035, 0.024, c2);
                    rig.tap(&mut mb, mid, bot, 0.024, 0.008, lighten(c2, 0.2));
                }
            }
        }
        "fish" => {
            let l = if sp.long { 1.42 } else { 1.0 };
            let wag = (ph * 9.0).sin() * 0.18;
            let wag2 = (ph * 9.0 - 0.9).sin() * 0.24;
            rig.ell(&mut mb, [wag * 0.10, 0.0, 0.0], 0.16, 0.20, 0.48 * l, c1);
            rig.ell(&mut mb, [wag * 0.08, -0.05, 0.02], 0.13, 0.14, 0.42 * l, c2);
            // forked tail fin
            rig.tap(&mut mb, [wag2 * 0.6, 0.0, -0.44 * l], [wag2 * 1.6, 0.20, -0.74 * l], 0.06, 0.015, c1);
            rig.tap(&mut mb, [wag2 * 0.6, 0.0, -0.44 * l], [wag2 * 1.6, -0.20, -0.74 * l], 0.06, 0.015, c1);
            // dorsal and ventral fins
            rig.tap(&mut mb, [0.0, 0.17, -0.02 * l], [0.0, 0.36, -0.26 * l], 0.07, 0.012, c2);
            rig.tap(&mut mb, [0.0, -0.15, 0.02 * l], [0.0, -0.28, -0.20 * l], 0.05, 0.012, c2);
            for sx in [-1.0f32, 1.0] {
                rig.tap(&mut mb, [sx * 0.10, -0.08, 0.14 * l], [sx * 0.30, -0.20 - wag * 0.3, 0.02 * l], 0.05, 0.012, c2);
                rig.ell(&mut mb, [sx * 0.115, 0.06, 0.32 * l], 0.042, 0.042, 0.042, [0.04, 0.04, 0.05, 1.0]);
                rig.ell(&mut mb, [sx * 0.125, 0.07, 0.33 * l], 0.018, 0.018, 0.018, [1.0, 1.0, 1.0, 1.0]);
            }
            rig.ell(&mut mb, [0.0, -0.02, 0.47 * l], 0.035, 0.03, 0.02, dk);
        }
        "snake" => {
            let n = 11;
            let back = 1.05;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let rr = 0.11 * (1.0 - t * 0.55) + 0.025;
                let wig = (ph * 5.0 + t * 5.5).sin() * 0.26 * t.max(0.1);
                let p = [wig, 0.08 + (t * 0.75).sin() * 0.16 + t * 0.10, back - t * 1.9];
                rig.ell(&mut mb, p, rr * 1.15, rr * 0.92, rr * 1.25, if i % 2 == 0 { c1 } else { c2 });
            }
            let hd = [(ph * 5.0 + 5.5).sin() * 0.26 * 0.92, 0.20, back + 0.10];
            rig.ell(&mut mb, hd, 0.12, 0.085, 0.16, c1);
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [hd[0] + sx * 0.06, hd[1] + 0.045, hd[2] + 0.05], 0.026, 0.026, 0.026, [1.0, 0.9, 0.2, 1.0]);
            }
            let tongue = ((ph * 1.6).sin() * 0.5 + 0.5).max(0.0);
            if tongue > 0.6 {
                rig.tap(&mut mb, [hd[0], hd[1] - 0.02, hd[2] + 0.15], [hd[0], hd[1] - 0.02, hd[2] + 0.15 + 0.16 * tongue], 0.012, 0.004, [0.9, 0.2, 0.25, 1.0]);
            }
        }
        "turtle" => {
            let sw = if m.alive { (ph * (if sp.swim { 2.5 } else { 5.0 })).sin() * 0.35 } else { 0.0 };
            let bob = (ph * 1.5).sin() * 0.02;
            rig.ell(&mut mb, [0.0, 0.34 + bob, 0.0], 0.44, 0.24, 0.52, c2);
            rig.ell(&mut mb, [0.0, 0.42 + bob, 0.0], 0.36, 0.22, 0.44, c1);
            rig.ell(&mut mb, [0.0, 0.16 + bob, 0.0], 0.32, 0.10, 0.40, c2);
            for i in 0..5 {
                let a = i as f32 / 5.0 * std::f32::consts::TAU;
                rig.ell(&mut mb, [a.cos() * 0.18, 0.55 + bob, a.sin() * 0.22], 0.12, 0.045, 0.13, dk);
            }
            let hc = [0.0, 0.26 + bob + sw * 0.02, 0.62];
            rig.tap(&mut mb, [0.0, 0.24 + bob, 0.42], hc, 0.11, 0.09, c2);
            rig.ell(&mut mb, hc, 0.13, 0.115, 0.16, c2);
            rig.tap(&mut mb, [0.0, 0.16 + bob, -0.48], [0.0, 0.10 + bob, -0.68], 0.055, 0.012, c2);
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [sx * 0.075, hc[1] + 0.045, hc[2] + 0.10], 0.028, 0.03, 0.028, [0.05, 0.04, 0.04, 1.0]);
                rig.tap(&mut mb, [sx * 0.28, 0.18 + bob, 0.34], [sx * (0.58 + sw * 0.25), 0.08 - sw * 0.22 + bob, 0.52 + sw * 0.30], 0.095, 0.03, c1);
                rig.tap(&mut mb, [sx * 0.26, 0.15 + bob, -0.34], [sx * (0.50 - sw * 0.20), 0.07 + sw * 0.16 + bob, -0.52], 0.075, 0.025, c1);
            }
        }
        "frog" => {
            let hop = if m.alive { ((ph * 3.0).sin() * 0.5 + 0.5) * 0.14 } else { 0.0 };
            rig.ell(&mut mb, [0.0, 0.30 + hop, 0.0], 0.31, 0.23, 0.35, c1);
            rig.ell(&mut mb, [0.0, 0.20 + hop, 0.06], 0.26, 0.14, 0.30, c2);
            rig.ell(&mut mb, [0.0, 0.24 + hop, 0.30], 0.24, 0.03, 0.06, dk);
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [sx * 0.15, 0.50 + hop, 0.20], 0.11, 0.11, 0.11, c2);
                rig.ell(&mut mb, [sx * 0.15, 0.53 + hop, 0.27], 0.048, 0.05, 0.045, [0.04, 0.04, 0.04, 1.0]);
                rig.ell(&mut mb, [sx * 0.155, 0.55 + hop, 0.30], 0.015, 0.015, 0.015, [1.0, 1.0, 1.0, 1.0]);
                rig.tap(&mut mb, [sx * 0.28, 0.24 + hop, -0.12], [sx * 0.40, 0.14 + hop, -0.34], 0.11, 0.085, c1);
                rig.tap(&mut mb, [sx * 0.40, 0.14 + hop, -0.34], [sx * 0.36, 0.05 + hop, 0.02], 0.085, 0.05, c1);
                rig.tap(&mut mb, [sx * 0.22, 0.16 + hop, 0.24], [sx * 0.26, 0.04, 0.36], 0.06, 0.04, c1);
            }
        }
        "slime" => {
            let b = if m.alive { (ph * 4.0).sin() * 0.5 + 0.5 } else { 0.5 };
            let sq = 0.14 * (b - 0.5);
            let hop = b * 0.10;
            rig.ell(&mut mb, [0.0, 0.34 + hop, 0.0], 0.50 * (1.0 - sq), 0.38 * (1.0 + sq), 0.50 * (1.0 - sq), c1);
            rig.ell(&mut mb, [0.0, 0.36 + hop, 0.02], 0.38 * (1.0 - sq), 0.27, 0.36 * (1.0 - sq), c2);
            rig.ell(&mut mb, [-0.16, 0.50 + hop, 0.28], 0.10, 0.07, 0.08, [1.0, 1.0, 1.0, 1.0]);
            rig.ell(&mut mb, [0.0, 0.10, -0.40], 0.14, 0.10, 0.13, c1);
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [sx * 0.17, 0.46 + hop, 0.36], 0.065, 0.08, 0.05, [0.05, 0.05, 0.06, 1.0]);
                rig.ell(&mut mb, [sx * 0.185, 0.48 + hop, 0.39], 0.022, 0.026, 0.02, [1.0, 1.0, 1.0, 1.0]);
                rig.ell(&mut mb, [sx * 0.42, 0.12, 0.16 * sx], 0.11, 0.12, 0.11, c1);
            }
        }
        "beetle" => {
            let wob = if m.alive { (ph * 2.0).sin() * 0.03 } else { 0.0 };
            rig.ell(&mut mb, [0.0, 0.34 + wob, 0.0], 0.36, 0.26, 0.50, c1);
            rig.ell(&mut mb, [0.0, 0.30 + wob, 0.46], 0.20, 0.16, 0.17, dk);
            rig.tap(&mut mb, [0.0, 0.40 + wob, 0.54], [0.0, 0.52 + wob, 0.92], 0.075, 0.012, c2);
            for sx in [-1.0f32, 1.0] {
                rig.ell(&mut mb, [sx * 0.16, 0.42 + wob, -0.08], 0.20, 0.20, 0.42, lighten(c2, 0.08));
                rig.ell(&mut mb, [sx * 0.185, 0.50 + wob, -0.10], 0.10, 0.10, 0.30, lighten(c2, 0.30));
                rig.ell(&mut mb, [sx * 0.11, 0.34 + wob, 0.56], 0.035, 0.035, 0.035, [1.0, 0.85, 0.3, 1.0]);
                rig.tap(&mut mb, [sx * 0.07, 0.36 + wob, 0.52], [sx * 0.16, 0.62 + wob, 0.72], 0.022, 0.006, dk);
                for (k, lz) in [0.28f32, 0.0, -0.28].iter().enumerate() {
                    let w = if m.alive { (ph * 10.0 + k as f32 * 2.0).sin() * 0.10 } else { 0.0 };
                    rig.tap(&mut mb, [sx * 0.28, 0.22 + wob, *lz], [sx * (0.52 + w), 0.0, *lz + w], 0.045, 0.018, dk);
                }
            }
        }
        "scorpion" => {
            let sw = if m.alive { (ph * 7.0).sin() * 0.6 } else { 0.0 };
            rig.ell(&mut mb, [0.0, 0.30, 0.10], 0.30, 0.20, 0.38, c1);
            rig.ell(&mut mb, [0.0, 0.30, -0.24], 0.26, 0.18, 0.24, c2);
            rig.ell(&mut mb, [0.0, 0.28, 0.48], 0.20, 0.14, 0.18, dk);
            // tail: five tapering segments arcing up over the back
            let mut prev = [0.0, 0.36, -0.44];
            for i in 1..=5 {
                let a = i as f32 / 5.0 * std::f32::consts::PI * 0.92;
                let p = [(ph * 3.0 + i as f32).sin() * 0.05 + sw * 0.02, 0.36 + a.sin() * 0.80, -0.44 - a.cos() * 0.55 + a.sin() * 0.26];
                rig.tap(&mut mb, prev, p, 0.085 * (1.0 - 0.10 * (i - 1) as f32), 0.085 * (1.0 - 0.10 * i as f32), if i % 2 == 0 { c1 } else { c2 });
                prev = p;
            }
            rig.tap(&mut mb, prev, [prev[0], prev[1] - 0.02, prev[2] + 0.22], 0.055, 0.008, dk);
            for sx in [-1.0f32, 1.0] {
                let open = 0.10 + sw.abs() * 0.10;
                let ar = [sx * 0.22, 0.26, 0.40];
                let el = [sx * 0.44, 0.24, 0.66];
                let wr = [sx * 0.34, 0.20, 0.90];
                rig.tap(&mut mb, ar, el, 0.085, 0.07, c1);
                rig.tap(&mut mb, el, wr, 0.075, 0.06, c1);
                rig.tap(&mut mb, wr, [wr[0] + sx * (0.10 + open), wr[1] + 0.02, wr[2] + 0.22], 0.065, 0.015, c2);
                rig.tap(&mut mb, wr, [wr[0] - sx * open, wr[1] + 0.02, wr[2] + 0.20], 0.05, 0.012, c2);
                for (k, lz) in [0.22f32, 0.0, -0.22].iter().enumerate() {
                    let w = if m.alive { (ph * 8.0 + k as f32 * 2.0).sin() * 0.08 } else { 0.0 };
                    rig.tap(&mut mb, [sx * 0.24, 0.20, *lz], [sx * (0.54 + w), 0.0, *lz + w], 0.04, 0.016, dk);
                }
            }
        }
        "crab" => {
            let sw = if m.alive { (ph * 9.0).sin() * 0.12 } else { 0.0 };
            let bob = if m.alive { (ph * 4.5).sin().abs() * 0.02 } else { 0.0 };
            rig.ell(&mut mb, [0.0, 0.26 + bob, 0.0], 0.42, 0.20, 0.36, c1);
            rig.ell(&mut mb, [0.0, 0.33 + bob, 0.04], 0.30, 0.12, 0.26, c2);
            for sx in [-1.0f32, 1.0] {
                rig.tap(&mut mb, [sx * 0.12, 0.38 + bob, 0.16], [sx * 0.15, 0.54 + bob, 0.20], 0.03, 0.025, c1);
                rig.ell(&mut mb, [sx * 0.15, 0.57 + bob, 0.21], 0.048, 0.048, 0.048, [0.05, 0.05, 0.06, 1.0]);
                rig.ell(&mut mb, [sx * 0.155, 0.585 + bob, 0.235], 0.018, 0.018, 0.018, [1.0, 1.0, 1.0, 1.0]);
                let ar = [sx * 0.34, 0.26 + bob, 0.20];
                let el = [sx * 0.58, 0.30 + bob + sw * 0.3, 0.40];
                let wr = [sx * 0.62, 0.34 + bob + sw * 0.5, 0.62];
                rig.tap(&mut mb, ar, el, 0.06, 0.05, c1);
                rig.tap(&mut mb, el, wr, 0.05, 0.04, c1);
                rig.ell(&mut mb, [wr[0] + sx * 0.02, wr[1] + 0.02, wr[2] + 0.08], 0.15, 0.085, 0.19, c2);
                rig.tap(&mut mb, [wr[0] + sx * 0.02, wr[1] + 0.02, wr[2] + 0.18], [wr[0] - sx * 0.02, wr[1], wr[2] + 0.36], 0.055, 0.012, c2);
                for (k, lz) in [0.14f32, -0.04, -0.22].iter().enumerate() {
                    let w = if m.alive { (ph * 9.0 + k as f32 * 1.7).sin() * 0.08 } else { 0.0 };
                    rig.tap(&mut mb, [sx * 0.36, 0.18 + bob, *lz], [sx * (0.64 + w), 0.02, *lz + w], 0.036, 0.014, dk);
                }
            }
        }
        _ => {
            rig.ell(&mut mb, [0.0, 0.35, 0.0], 0.40, 0.35, 0.40, c1);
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

    // Contact shadows for static landmarks (houses, waystones, giant trees, ruins, camps) so they
    // sit on the ground instead of floating on a flat field.
    for s in world::sites_near(focus.x, focus.z, 140.0) {
        if (s.x - focus.x).hypot(s.z - focus.z) > 130.0 {
            continue;
        }
        let yaw = -s.rot;
        let gy = world::height_at(s.pad_x, s.pad_z);
        add_shadow_yaw(alpha, s.pad_x, s.pad_z, gy + 0.09, 0.95, 0.85, 0.0, 0.38);
        match s.kind {
            world::Kind::Village | world::Kind::Capital => {
                for h in world::house_layout(s.kind) {
                    let (hx, hz) = world::rot_local(&s, h.lx, h.lz);
                    if (hx - focus.x).hypot(hz - focus.z) > 165.0 {
                        continue;
                    }
                    let hy = world::height_at(hx, hz);
                    add_shadow_yaw(alpha, hx, hz, hy + 0.09, h.hx * 1.10, h.hz * 1.10, yaw, 0.32);
                }
            }
            world::Kind::Tree => {
                let y = world::height_at(s.x, s.z);
                add_shadow_yaw(alpha, s.x, s.z, y + 0.09, 15.0, 13.5, 0.0, 0.26);
            }
            world::Kind::Legendary => {
                let (px, pz) = world::rot_local(&s, 0.0, 0.0);
                let y = world::height_at(px, pz);
                add_shadow_yaw(alpha, px, pz, y + 0.09, 26.0, 24.0, yaw, 0.24);
            }
            world::Kind::Camp => {
                for (lx, lz, r) in [(-6.0f32, -2.0f32, 3.4f32), (6.0, 3.0, 3.0)] {
                    let (px, pz) = world::rot_local(&s, lx, lz);
                    let y = world::height_at(px, pz);
                    add_shadow_yaw(alpha, px, pz, y + 0.09, r, r, yaw, 0.30);
                }
            }
            world::Kind::Ruins => {
                for (lx, lz) in [(-9.0f32, -9.0f32), (9.0, -9.0), (-9.0, 9.0), (9.0, 9.0)] {
                    let (px, pz) = world::rot_local(&s, lx, lz);
                    let y = world::height_at(px, pz);
                    add_shadow_yaw(alpha, px, pz, y + 0.09, 2.2, 2.0, yaw, 0.28);
                }
            }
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
        let charge_m = g.charge.map(|c| (c.2 / 1.15).clamp(0.0, 1.0)).unwrap_or(0.0);
        build_player(opaque, p, g.time, charge_m);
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
        add_ground_ring(glow, r.pos + V3::new(0.0, 0.03, 0.0), r.radius * 0.62, 0.10 + 0.18 * (1.0 - t), [1.0, 0.98, 0.86, 0.55 * a * 1.2], 32);
        add_ground_dash_ring(glow, r.pos + V3::new(0.0, 0.02, 0.0), r.radius * 1.12, 0.08, [r.color[0], r.color[1], r.color[2], 0.6 * a], 12, 0.5, -g.time * 2.2);
        add_glow(glow, r.pos + V3::new(0.0, 0.15, 0.0), cam_r, cam_u, r.radius * 0.35, [r.color[0], r.color[1], r.color[2], 0.25 * a]);
    }

    // Additive glow particles: shrink to 20 %, fade in fast and out softly (HTML Particles).
    for pt in &g.particles {
        let t = 1.0 - (pt.life / pt.max_life).clamp(0.0, 1.0);
        let fade = ((1.0 - t) * 2.2).min(1.0) * (t * 12.0 + 0.2).min(1.0);
        let size = pt.size * (1.0 - 0.8 * t) * 1.35;
        let col = [pt.color[0], pt.color[1], pt.color[2], pt.color[3] * fade * 1.25];
        add_glow(glow, pt.pos, cam_r, cam_u, size, col);
        add_glow(glow, pt.pos, cam_r, cam_u, size * 0.42, [1.0, 0.98, 0.90, col[3] * 0.75]);
    }

    // Magic visuals (HTML MAGIC.fx): aura bursts, the Doom black hole, blast pillars and bolts.
    for fx in &g.magic_fx {
        let u = (fx.t / fx.life.max(0.01)).clamp(0.0, 1.0);
        let fade = (1.0 - u) * (1.0 - u);
        let c = fx.color;
        match fx.kind {
            0 => {
                // Aura: expanding elemental ring, rotating rune rings and a rising column of light.
                let rad = 0.7 + fx.m * (0.4 + 2.8 * (u * (2.0 - u)));
                let base = fx.pos;
                add_ground_ring(glow, base, rad, 0.16 + 0.30 * (1.0 - u), [c[0], c[1], c[2], 0.9 * fade], 40);
                add_ground_ring(glow, base + V3::new(0.0, 0.06, 0.0), rad * 0.62, 0.10 + 0.18 * (1.0 - u), [1.0, 0.98, 0.86, 0.55 * fade], 32);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.04, 0.0), rad * 1.14, 0.10, [c[0], c[1], c[2], 0.75 * fade], 12, 0.5, -g.time * 2.2);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.08, 0.0), rad * 0.42, 0.08, [1.0, 0.98, 0.90, 0.70 * fade], 8, 0.55, g.time * 3.0);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.10, 0.0), rad * 0.85, 0.07, [c[0], c[1], c[2], 0.65 * fade], 10, 0.4, g.time * 2.0);
                add_glow(glow, base + V3::new(0.0, 0.25, 0.0), cam_r, cam_u, rad * 0.22, [1.0, 0.98, 0.88, 0.55 * fade]);
                for k in 0..8 {
                    let a = k as f32 * 0.785 + g.time * 2.4;
                    let p = base + V3::new(a.cos() * rad * 0.82, 0.45 + 1.9 * u + 0.35 * (k % 3) as f32, a.sin() * rad * 0.82);
                    add_glow(glow, p, cam_r, cam_u, (0.50 + 0.10 * (k % 2) as f32) * fx.m + 0.25, [c[0] * 0.6 + 0.4, c[1] * 0.6 + 0.4, c[2] * 0.6 + 0.4, 0.60 * fade]);
                }
                add_glow(glow, base + V3::new(0.0, 0.9 + 1.4 * u, 0.0), cam_r, cam_u, (1.6 + 2.4 * u) * fx.m, [c[0], c[1], c[2], 0.34 * fade]);
                add_glow(glow, base + V3::new(0.0, 0.5 + 0.6 * u, 0.0), cam_r, cam_u, (0.8 + 1.0 * u) * fx.m, [1.0, 0.97, 0.86, 0.42 * fade]);
            }
            1 => {
                // Doom: a dark core with counter-rotating violet rings, a halo and in-falling motes.
                let r = fx.m * (0.75 + 0.25 * (1.0 - u));
                let core = fx.pos + V3::new(0.0, 1.4, 0.0);
                add_octahedron(alpha, core, r * 0.8, r, r * 0.8, [0.02, 0.01, 0.05, 0.98]);
                add_ground_ring(glow, fx.pos, r * 1.9, 0.34 + 0.22 * (1.0 - u), [0.62, 0.34, 1.0, 0.85 * fade + 0.1], 40);
                add_ground_dash_ring(glow, fx.pos + V3::new(0.0, 0.04, 0.0), r * 2.35, 0.18, [0.80, 0.52, 1.0, 0.8 * fade + 0.08], 10, 0.45, g.time * 2.6);
                add_ground_dash_ring(glow, fx.pos + V3::new(0.0, 0.07, 0.0), r * 1.55, 0.14, [0.45, 0.28, 1.0, 0.8 * fade + 0.08], 8, 0.5, -g.time * 3.4);
                add_glow(glow, core, cam_r, cam_u, r * 3.2, [0.30, 0.16, 0.62, 0.42 * fade + 0.08]);
                add_glow(glow, core, cam_r, cam_u, r * 1.5, [0.72, 0.46, 1.0, 0.30 * fade + 0.06]);
                for k in 0..9 {
                    let a = k as f32 * 0.698 + g.time * 3.6;
                    let rr = r * (2.5 - 1.6 * u) * (0.75 + 0.25 * (k % 3) as f32);
                    let p = fx.pos + V3::new(a.cos() * rr, 0.9 + 0.9 * (a * 2.0 + g.time * 3.0).sin(), a.sin() * rr);
                    add_glow(glow, p, cam_r, cam_u, 0.40, [0.80, 0.56, 1.0, 0.72 * fade + 0.08]);
                }
            }
            2 => {
                // Blast pillar: fast shock rings, a hot white core and a column of elemental light.
                let rad = fx.m.max(1.0);
                let base = fx.pos;
                add_ground_ring(glow, base, rad * (0.30 + 1.05 * u), 0.20 + 0.45 * (1.0 - u), [c[0], c[1], c[2], 0.95 * fade], 40);
                add_ground_ring(glow, base + V3::new(0.0, 0.05, 0.0), rad * (0.18 + 0.62 * u), 0.12, [1.0, 0.98, 0.88, 0.85 * fade], 32);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.08, 0.0), rad * (0.25 + 0.80 * u), 0.12, [1.0, 0.96, 0.84, 0.75 * fade], 12, 0.5, g.time * 3.2);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.12, 0.0), rad * (0.55 + 0.35 * u), 0.09, [c[0], c[1], c[2], 0.6 * fade], 10, 0.45, -g.time * 2.6);
                add_glow(glow, base + V3::new(0.0, 0.2, 0.0), cam_r, cam_u, rad * 0.35, [1.0, 0.98, 0.86, 0.45 * fade]);
                let hgt = 2.4 + rad * 0.55;
                for k in 0..4 {
                    let yy = 0.7 + hgt * k as f32 / 3.0;
                    let sz = (1.5 + rad * 0.26) * (1.0 - 0.16 * k as f32) * (1.0 - 0.45 * u);
                    add_glow(glow, base + V3::new(0.0, yy, 0.0), cam_r, cam_u, sz, [c[0], c[1], c[2], 0.52 * fade]);
                }
                add_glow(glow, base + V3::new(0.0, 0.85, 0.0), cam_r, cam_u, rad * 0.55 * (1.0 - 0.5 * u), [1.0, 0.96, 0.82, 0.80 * fade]);
                add_glow(glow, base + V3::new(0.0, 0.35, 0.0), cam_r, cam_u, rad * (0.85 + 0.5 * u), [c[0], c[1], c[2], 0.36 * fade]);
                for k in 0..8 {
                    let a = k as f32 * 0.785 + g.time * 1.6 + fx.pos.x * 0.1;
                    let rr = rad * (0.45 + 0.12 * (k % 4) as f32);
                    let rise = ((u * 1.7 + k as f32 * 0.17) % 1.0) * hgt;
                    let p = base + V3::new(a.cos() * rr, 0.4 + rise, a.sin() * rr);
                    add_glow(glow, p, cam_r, cam_u, 0.34 + 0.10 * (k % 2) as f32, [c[0] * 0.6 + 0.4, c[1] * 0.6 + 0.4, c[2] * 0.6 + 0.4, 0.78 * fade]);
                }
            }
            3 => {
                // Sky bolt: jagged ribbon from the clouds to the ground with a flicker and impact flash.
                let hgt = fx.m.max(3.0);
                let flick = 0.72 + 0.28 * (g.time * 46.0 + fx.pos.x).sin();
                let mut pts = [V3::ZERO; 9];
                for (k, p) in pts.iter_mut().enumerate() {
                    let t = k as f32 / 8.0;
                    let jx = (((k * 37) % 7) as f32 - 3.0) * 0.16 * (0.35 + t);
                    let jz = (((k * 53) % 5) as f32 - 2.0) * 0.14 * (0.35 + t);
                    *p = fx.pos + V3::new(jx, 0.08 + hgt * t, jz);
                }
                let core = [0.88, 0.82, 1.0, 0.95 * fade * flick];
                let halo = [c[0], c[1], c[2], 0.36 * fade * flick];
                add_trail(glow, &pts, g.cam_pos, 0.85, halo);
                add_trail(glow, &pts, g.cam_pos, 0.30, core);
                add_ground_ring(glow, fx.pos + V3::new(0.0, 0.04, 0.0), 1.2 + 3.4 * u, 0.16 + 0.22 * (1.0 - u), [c[0], c[1], c[2], 0.90 * fade], 32);
                add_glow(glow, fx.pos + V3::new(0.0, 0.5, 0.0), cam_r, cam_u, 2.2 + 2.0 * (1.0 - u), [0.90, 0.84, 1.0, 0.72 * fade * flick]);
                add_glow(glow, pts[8], cam_r, cam_u, 1.4, halo);
            }
            4 => {
                // Stone spikes: a ring of jagged stone pillars erupts and sinks back.
                let r = fx.m.max(1.5);
                let base = fx.pos;
                let grow = if u < 0.20 { (u / 0.20).powf(0.55) } else if u < 0.68 { 1.0 } else { 1.0 - ((u - 0.68) / 0.32).powf(1.4) * 0.88 };
                let env = grow.clamp(0.0, 1.0);
                add_ground_ring(glow, base, r * (0.30 + 0.70 * (u / 0.25).min(1.0)), 0.26, [c[0], c[1], c[2], 0.85 * (1.0 - 0.5 * u)], 36);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.04, 0.0), r * 0.80, 0.11, [1.0, 0.90, 0.66, 0.70 * (1.0 - u)], 9, 0.5, g.time * 1.6);
                for k in 0..10 {
                    let a = (k as f32 / 10.0) * std::f32::consts::TAU + 0.35 + 0.12 * (k % 3) as f32;
                    let rr2 = r * (0.14 + 0.72 * (((k * 37) % 10) as f32 / 10.0));
                    let sx = base.x + a.cos() * rr2;
                    let sz = base.z + a.sin() * rr2;
                    let sy = world::floor_at(sx, sz) + 0.04;
                    let hgt = (1.15 + 1.35 * (((k * 53) % 7) as f32 / 7.0)) * r * 0.28 * env;
                    let lean = 0.34 * ((((k * 29) % 5) as f32 / 5.0) - 0.5);
                    let dir = V3::new(a.cos() * lean, 1.0, a.sin() * lean).norm();
                    let wid = (0.34 + 0.10 * (k % 2) as f32) * r * 0.30 * (0.55 + 0.45 * env);
                    let cc = [0.40 + 0.05 * (k % 3) as f32, 0.32 + 0.02 * (k % 2) as f32, 0.25, 0.96];
                    let p0 = V3::new(sx, sy, sz);
                    add_octahedron(alpha, p0 + dir * hgt * 0.55, wid, hgt * 0.62, wid, cc);
                    add_glow(glow, p0 + dir * hgt, cam_r, cam_u, 0.40 + 0.10 * (k % 3) as f32, [0.96, 0.76, 0.42, 0.42 * fade + 0.10]);
                    add_glow(glow, p0 + V3::new(0.0, 0.15, 0.0), cam_r, cam_u, 1.05 * env, [0.78, 0.62, 0.42, 0.30 * (1.0 - u)]);
                }
            }
            5 => {
                // Ice crystals: sharp blue shards burst up in a wide ring.
                let r = fx.m.max(1.5);
                let base = fx.pos;
                let grow = if u < 0.16 { (u / 0.16).powf(0.55) } else if u < 0.72 { 1.0 } else { 1.0 - ((u - 0.72) / 0.28).powf(1.4) * 0.9 };
                let env = grow.clamp(0.0, 1.0);
                add_ground_ring(glow, base, r * (0.35 + 0.65 * (u / 0.22).min(1.0)), 0.24, [c[0], c[1], c[2], 0.85 * (1.0 - 0.45 * u)], 36);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.03, 0.0), r * 0.74, 0.12, [0.90, 0.98, 1.0, 0.80 * (1.0 - 0.5 * u)], 6, 0.55, g.time * 1.8);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.06, 0.0), r * 0.50, 0.09, [0.62, 0.86, 1.0, 0.75 * (1.0 - 0.5 * u)], 6, 0.5, -g.time * 2.4);
                for k in 0..11 {
                    let a = (k as f32 / 11.0) * std::f32::consts::TAU + 0.2;
                    let rr2 = r * (0.16 + 0.74 * (((k * 41) % 11) as f32 / 11.0));
                    let sx = base.x + a.cos() * rr2;
                    let sz = base.z + a.sin() * rr2;
                    let sy = world::floor_at(sx, sz) + 0.04;
                    let hgt = (1.15 + 1.45 * (((k * 23) % 9) as f32 / 9.0)) * r * 0.28 * env;
                    let wid = (0.22 + 0.09 * (k % 2) as f32) * r * 0.30 * (0.55 + 0.45 * env);
                    let cc = if k % 3 == 0 { [0.90, 0.98, 1.0, 0.95] } else { [0.60, 0.88, 1.0, 0.93] };
                    let p0 = V3::new(sx, sy, sz);
                    add_octahedron(alpha, p0 + V3::new(0.0, hgt * 0.58, 0.0), wid, hgt * 0.68, wid, cc);
                    add_glow(glow, p0 + V3::new(0.0, hgt * 0.75, 0.0), cam_r, cam_u, 0.42, [0.72, 0.94, 1.0, 0.45 * fade + 0.14]);
                }
                add_glow(glow, base + V3::new(0.0, 0.7 + 0.6 * u, 0.0), cam_r, cam_u, r * 0.55 * (1.0 - 0.3 * u), [0.80, 0.96, 1.0, 0.42 * fade + 0.10]);
                for k in 0..12 {
                    let a = k as f32 * 0.524 + g.time * 1.3;
                    let rise = (u * 1.6 + k as f32 * 0.19) % 1.0;
                    let p = base + V3::new(a.cos() * r * (0.35 + 0.45 * rise), 0.25 + rise * (2.2 + r * 0.22), a.sin() * r * (0.35 + 0.45 * rise));
                    add_glow(glow, p, cam_r, cam_u, 0.26 + 0.12 * (k % 3) as f32, [0.88, 0.97, 1.0, 0.80 * fade + 0.08]);
                }
            }
            6 => {
                // Cyclone: stacked spinning rings form a funnel with a column of wind.
                let r = fx.m.max(2.0);
                let base = fx.pos;
                let spin = g.time * 6.0;
                let open = (u / 0.14).min(1.0) * ((1.0 - u) / 0.22).min(1.0);
                let hgt = 2.6 + r * 0.62;
                for k in 0..8 {
                    let f = k as f32 / 7.0;
                    let y = 0.22 + f * hgt * open;
                    let rad = r * (0.26 + 0.72 * f) * (0.55 + 0.45 * open);
                    add_ground_dash_ring(glow, base + V3::new(0.0, y, 0.0), rad, 0.17, [c[0], c[1], c[2], (0.38 + 0.42 * f) * (0.6 + 0.4 * fade)], 11, 0.5, spin + k as f32 * 0.9);
                    add_ground_dash_ring(glow, base + V3::new(0.0, y + 0.03, 0.0), rad * 0.74, 0.10, [0.94, 0.90, 1.0, (0.20 + 0.24 * f) * (0.5 + 0.5 * fade)], 8, 0.45, -spin * 1.3 - k as f32 * 0.7);
                }
                for k in 0..5 {
                    let f = k as f32 / 4.0;
                    add_glow(glow, base + V3::new(0.0, 0.45 + f * hgt * 0.85, 0.0), cam_r, cam_u, r * (0.30 + 0.52 * f) * open, [c[0], c[1], c[2], 0.16 * fade + 0.04]);
                }
                for k in 0..16 {
                    let a = k as f32 * 0.393 + spin * 1.6 + u * 2.4;
                    let f = (k as f32 * 0.147 + u * 1.7) % 1.0;
                    let rr2 = r * (0.26 + 0.72 * f) * open;
                    let p = base + V3::new(a.cos() * rr2, 0.25 + f * hgt * open, a.sin() * rr2);
                    add_glow(glow, p, cam_r, cam_u, 0.30 + 0.16 * f + 0.06 * (k % 2) as f32, [0.88, 0.82, 1.0, 0.55 * fade + 0.08]);
                }
                add_ground_ring(glow, base, r * (0.45 + 0.55 * (u / 0.25).min(1.0)), 0.26, [c[0], c[1], c[2], 0.62 * fade], 36);
                add_glow(glow, base + V3::new(0.0, 0.35, 0.0), cam_r, cam_u, r * 0.55, [1.0, 0.96, 0.88, 0.24 * fade]);
            }
            7 => {
                // Flame pillars: a ring of fire columns rises around the blast.
                let r = fx.m.max(2.5);
                let base = fx.pos;
                let env = ((u / 0.16).min(1.0) * ((1.0 - u) / 0.55).min(1.0)).clamp(0.0, 1.0);
                add_ground_ring(glow, base, r * (0.35 + 0.65 * (u / 0.3).min(1.0)), 0.26, [c[0], c[1], c[2], 0.85 * fade], 40);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.03, 0.0), r * 0.86, 0.12, [1.0, 0.86, 0.52, 0.75 * fade], 12, 0.5, g.time * 3.2);
                for k in 0..7 {
                    let a = k as f32 / 7.0 * std::f32::consts::TAU + 0.25;
                    let rad = r * (0.56 + 0.14 * (k % 2) as f32);
                    let bx = base.x + a.cos() * rad;
                    let bz = base.z + a.sin() * rad;
                    let by = world::floor_at(bx, bz) + 0.05;
                    let col_h = (2.1 + 0.55 * (k % 3) as f32 + r * 0.16) * env;
                    let wid = 0.78 + 0.08 * r;
                    for j in 0..5 {
                        let f = j as f32 / 4.0;
                        let wob = 0.16 * (g.time * 12.0 + k as f32 * 1.7 + j as f32).sin() * f * env;
                        let p = V3::new(bx + wob, by + 0.25 + f * col_h, bz + wob * 0.6);
                        add_glow(glow, p, cam_r, cam_u, wid * (1.05 - 0.50 * f) * (0.5 + 0.5 * env), [c[0], c[1], c[2], 0.72 * (1.0 - f * 0.45) * fade + 0.08]);
                        add_glow(glow, p, cam_r, cam_u, wid * (0.40 - 0.17 * f) * (0.5 + 0.5 * env), [1.0, 0.80, 0.40, 0.52 * (1.0 - f * 0.55) * fade + 0.06]);
                    }
                    for j in 0..3 {
                        let rise = (g.time * 2.0 + k as f32 * 0.31 + j as f32 * 0.33) % 1.0;
                        let p = V3::new(bx + 0.3 * (g.time * 3.0 + j as f32).sin(), by + 0.4 + rise * (col_h + 0.8), bz);
                        add_glow(glow, p, cam_r, cam_u, 0.24 + 0.10 * (j % 2) as f32, [1.0, 0.72, 0.28, 0.62 * (1.0 - rise) * fade + 0.04]);
                    }
                }
                add_glow(glow, base + V3::new(0.0, 0.8, 0.0), cam_r, cam_u, r * 0.45, [1.0, 0.60, 0.22, 0.20 * fade]);
            }
            8 => {
                // Ground shock: a fast ring plus jagged fissures that crawl outward.
                let r = fx.m.max(2.0);
                let base = fx.pos;
                let grow = (u / 0.32).min(1.0);
                let f8 = (1.0 - u).powf(0.9);
                add_ground_ring(glow, base, r * (0.30 + 0.70 * grow), 0.30 + 0.28 * (1.0 - u), [c[0], c[1], c[2], 0.92 * f8], 48);
                add_ground_ring(glow, base + V3::new(0.0, 0.05, 0.0), r * (0.16 + 0.50 * grow), 0.14, [1.0, 0.95, 0.78, 0.72 * f8], 36);
                add_ground_dash_ring(glow, base + V3::new(0.0, 0.08, 0.0), r * (0.25 + 0.65 * grow), 0.11, [c[0], c[1], c[2], 0.75 * f8], 10, 0.5, g.time * 2.4);
                for k in 0..9 {
                    let a0 = k as f32 / 9.0 * std::f32::consts::TAU + (k % 2) as f32 * 0.24 + 0.12;
                    let len = r * (0.58 + 0.36 * (((k * 41) % 9) as f32 / 9.0)) * grow;
                    let mut pts = [V3::ZERO; 6];
                    for (j, p) in pts.iter_mut().enumerate() {
                        let tt = j as f32 / 5.0;
                        let wig = if j == 0 || j == 5 { 0.0 } else { ((((k * 17 + j * 31) % 7) as f32 / 7.0) - 0.5) * 0.85 };
                        let ang = a0 + wig * tt;
                        let rr2 = len * tt;
                        let x = base.x + ang.cos() * rr2;
                        let z = base.z + ang.sin() * rr2;
                        *p = V3::new(x, world::floor_at(x, z) + 0.10, z);
                    }
                    add_trail(glow, &pts, g.cam_pos, 0.92 * (1.0 - 0.22 * u) + 0.18, [c[0], c[1], c[2], 0.92 * f8]);
                    add_trail(glow, &pts, g.cam_pos, 0.40, [1.0, 0.96, 0.82, 0.85 * f8]);
                    add_glow(glow, pts[5], cam_r, cam_u, 1.15, [c[0], c[1], c[2], 0.48 * f8]);
                    add_glow(glow, pts[4], cam_r, cam_u, 0.72, [1.0, 0.92, 0.70, 0.44 * f8]);
                    add_glow(glow, pts[3], cam_r, cam_u, 0.60, [1.0, 0.86, 0.56, 0.36 * f8]);
                    add_glow(glow, pts[2], cam_r, cam_u, 0.56, [1.0, 0.86, 0.56, 0.34 * f8]);
                }
                add_glow(glow, base + V3::new(0.0, 0.55, 0.0), cam_r, cam_u, r * 0.55 * (1.0 - 0.35 * u), [c[0], c[1], c[2], 0.36 * f8]);
                add_glow(glow, base + V3::new(0.0, 0.25, 0.0), cam_r, cam_u, r * 0.26, [1.0, 0.95, 0.82, 0.52 * f8]);
            }
            _ => {
                // Sky rift: an elemental tear opens high above and drops shafts of light.
                let r = fx.m.max(2.0);
                let env = ((u / 0.16).min(1.0) * ((1.0 - u) / 0.28).min(1.0)).clamp(0.0, 1.0);
                let ctr = fx.pos + V3::new(0.0, 9.5 + r * 1.0, 0.0);
                let pr = r * 1.55;
                for k in 0..14 {
                    let a = k as f32 / 14.0 * std::f32::consts::TAU + g.time * 0.9;
                    let p = ctr + V3::new(a.cos() * pr, a.sin() * pr * 0.40, a.sin() * pr * 0.30);
                    add_glow(glow, p, cam_r, cam_u, (1.05 + r * 0.26) * env, [c[0], c[1], c[2], 0.18 * env]);
                    add_glow(glow, p, cam_r, cam_u, (0.45 + r * 0.07) * env, [1.0, 0.94, 0.82, 0.30 * env]);
                }
                add_glow(glow, ctr, cam_r, cam_u, r * 1.6 * env, [c[0], c[1], c[2], 0.12 * env]);
                add_glow(glow, ctr, cam_r, cam_u, r * 0.7 * env, [1.0, 0.92, 0.78, 0.22 * env]);
                for k in 0..5 {
                    let a = k as f32 * 1.257 + g.time * 0.8;
                    let gx = fx.pos.x + a.cos() * r * 0.95;
                    let gz = fx.pos.z + a.sin() * r * 0.95;
                    let gy = world::floor_at(gx, gz);
                    let pts = [ctr + V3::new(a.cos() * r * 1.2, -r * 0.35, a.sin() * r * 0.35), V3::new(gx, gy + 0.12, gz)];
                    add_trail(glow, &pts, g.cam_pos, 0.85 * env, [c[0], c[1], c[2], 0.10 * env]);
                    add_trail(glow, &pts, g.cam_pos, 0.28 * env, [1.0, 0.92, 0.80, 0.08 * env]);
                    add_glow(glow, V3::new(gx, gy + 0.3, gz), cam_r, cam_u, 0.95 * env, [c[0], c[1], c[2], 0.20 * env]);
                }
            }
        }
    }

    // Charge sigil: a rotating rune circle under the player while a skill charges (HTML charge sigils).
    if let Some((el, _, ct)) = g.charge {
        let e = crate::game::ELEMENTS[el.min(crate::game::ELEMENTS.len() - 1)];
        let c = e.color;
        let u = (ct / 1.15).clamp(0.0, 1.0);
        let pp = g.player.pos;
        let base = V3::new(pp.x, world::floor_at(pp.x, pp.z) + 0.09, pp.z);
        let rr = 1.5 + 1.7 * u;
        add_ground_dash_ring(glow, base, rr, 0.13 + 0.09 * u, [c[0], c[1], c[2], 0.75 + 0.25 * u], 12, 0.55, g.time * 1.8);
        add_ground_ring(glow, base + V3::new(0.0, 0.02, 0.0), rr * 0.62, 0.08, [1.0, 0.97, 0.88, 0.55], 24);
        add_ground_dash_ring(glow, base + V3::new(0.0, 0.02, 0.0), rr * 0.62, 0.10, [c[0], c[1], c[2], 0.85], 6, 0.4, -g.time * 2.6);
        add_ground_dash_ring(glow, base + V3::new(0.0, 0.03, 0.0), rr * 1.35, 0.06, [1.0, 0.97, 0.88, 0.45 + 0.2 * u], 16, 0.35, g.time * 2.4);
        add_glow(glow, base + V3::new(0.0, 0.35 + 0.6 * u, 0.0), cam_r, cam_u, 0.6 + 0.8 * u, [c[0], c[1], c[2], 0.45]);
        for k in 0..6 {
            let a = k as f32 * 1.047 + g.time * 1.8;
            let dx = a.cos() * rr;
            let dz = a.sin() * rr;
            add_glow(glow, base + V3::new(dx, 0.18, dz), cam_r, cam_u, 0.38 + 0.16 * u, [c[0], c[1], c[2], 0.85]);
        }
        // Rising sparks inside the circle.
        for k in 0..5 {
            let a = k as f32 * 1.257 + g.time * 3.0 + u * 4.0;
            let hgt = ((g.time * 2.2 + k as f32 * 0.7) % 1.0) * (1.4 + 1.6 * u);
            add_glow(glow, base + V3::new(a.cos() * rr * 0.7, 0.3 + hgt, a.sin() * rr * 0.7), cam_r, cam_u, 0.28, [c[0], c[1], c[2], 0.75 * (1.0 - hgt / (2.6 + 1.0 * u))]);
        }
        // Element-flavoured charge show.
        match el.min(4) {
            0 => {
                // Fire: flame tongues spiral up around the caster.
                for k in 0..6 {
                    let a = k as f32 * 1.047 + g.time * 2.8;
                    let rise = (g.time * 1.5 + k as f32 * 0.23) % 1.0;
                    let rad2 = rr * (0.95 - 0.45 * rise);
                    let p = base + V3::new(a.cos() * rad2, 0.25 + rise * (1.8 + 1.4 * u), a.sin() * rad2);
                    let f = 1.0 - rise;
                    add_glow(glow, p, cam_r, cam_u, 0.46 + 0.30 * u + 0.2 * f, [1.0, 0.44, 0.12, 0.55 * f + 0.12]);
                    add_glow(glow, p, cam_r, cam_u, 0.22 + 0.10 * u, [1.0, 0.86, 0.44, 0.70 * f + 0.1]);
                }
            }
            1 => {
                // Earth: stones orbit the ring at hand height.
                for k in 0..6 {
                    let a = k as f32 * 1.047 + g.time * 2.0;
                    let bx = base.x + a.cos() * rr * 0.92;
                    let bz = base.z + a.sin() * rr * 0.92;
                    let by = world::floor_at(bx, bz) + 0.40 + 0.22 * ((a * 2.0 + g.time * 2.6).sin().abs());
                    let sz = (0.16 + 0.08 * u) * (0.8 + 0.3 * (k % 2) as f32);
                    add_octahedron(alpha, V3::new(bx, by, bz), sz, sz * 1.25, sz, [0.62, 0.46, 0.26, 0.95]);
                    add_glow(glow, V3::new(bx, by, bz), cam_r, cam_u, sz * 3.4, [0.96, 0.74, 0.40, 0.40]);
                }
            }
            2 => {
                // Frost: ice shards grow from the ring and hover.
                for k in 0..6 {
                    let a = k as f32 * 1.047 - g.time * 1.6;
                    let bx = base.x + a.cos() * rr * 0.86;
                    let bz = base.z + a.sin() * rr * 0.86;
                    let by = world::floor_at(bx, bz) + 0.72 + 0.14 * (g.time * 3.0 + k as f32).sin();
                    add_octahedron(alpha, V3::new(bx, by, bz), 0.11 + 0.04 * u, 0.46 + 0.18 * u, 0.11 + 0.04 * u, [0.66, 0.92, 1.0, 0.92]);
                    add_glow(glow, V3::new(bx, by, bz), cam_r, cam_u, 0.62 + 0.2 * u, [0.44, 0.80, 1.0, 0.42]);
                    add_glow(glow, V3::new(bx, by + 0.3, bz), cam_r, cam_u, 0.24, [0.94, 0.99, 1.0, 0.65]);
                }
            }
            3 => {
                // Storm: small arcs jump between the ring and the caster's hands.
                let flick = 0.65 + 0.35 * (g.time * 36.0).sin();
                let hand = g.player.pos + V3::new(0.0, 1.25 + 0.45 * u, 0.0);
                for k in 0..4 {
                    let a = k as f32 * 1.571 + g.time * 5.2;
                    let p0 = V3::new(base.x + a.cos() * rr, base.y + 0.12, base.z + a.sin() * rr);
                    let p1 = p0 + (hand - p0) * 0.36 + V3::new(a.sin() * 0.5, 0.35, -a.cos() * 0.5);
                    let p2 = p0 + (hand - p0) * 0.72 + V3::new(-a.sin() * 0.4, 0.25, a.cos() * 0.4);
                    let pts = [p0, p1, p2, hand];
                    add_trail(glow, &pts, g.cam_pos, 0.20, [0.66, 0.52, 1.0, 0.85 * flick]);
                    add_trail(glow, &pts, g.cam_pos, 0.08, [0.96, 0.92, 1.0, 0.90 * flick]);
                }
                add_glow(glow, hand, cam_r, cam_u, 0.95 + 0.65 * u, [0.72, 0.58, 1.0, 0.50 * flick + 0.1]);
                add_glow(glow, hand, cam_r, cam_u, 0.42 + 0.2 * u, [0.95, 0.92, 1.0, 0.75]);
            }
            _ => {
                // Strength: four gold plates orbit and pulse while the power builds.
                for k in 0..4 {
                    let a = k as f32 * 1.571 + g.time * 1.5;
                    let bx = base.x + a.cos() * rr * 0.95;
                    let bz = base.z + a.sin() * rr * 0.95;
                    let by = base.y + 0.45 + 0.30 * (g.time * 3.4 + k as f32 * 1.4).sin() * u;
                    add_octahedron(alpha, V3::new(bx, by, bz), 0.24 + 0.08 * u, 0.28 + 0.10 * u, 0.24 + 0.08 * u, [1.0, 0.78, 0.32, 0.95]);
                    add_glow(glow, V3::new(bx, by, bz), cam_r, cam_u, 1.05 + 0.45 * u, [1.0, 0.70, 0.24, 0.42]);
                }
                add_glow(glow, base + V3::new(0.0, 0.9 + 0.6 * u, 0.0), cam_r, cam_u, 1.5 + 1.2 * u, [1.0, 0.78, 0.34, 0.35]);
            }
        }
    }

    // Pending skill blasts: each cast style has its own target mark and falling body.
    for b in &g.booms {
        let c = b.color;
        let lead = b.t.max(0.0);
        let u = (1.0 - (lead / 1.4).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let gr = b.radius * (0.22 + 0.78 * u);
        let gy = b.pos.y.max(world::floor_at(b.pos.x, b.pos.z) + 0.14);
        let gc = V3::new(b.pos.x, gy, b.pos.z);
        let seed = b.pos.x * 1.7 + b.pos.z * 2.3;
        // Target mark.
        add_ground_ring(glow, gc, gr, 0.18 + 0.26 * u, [c[0], c[1], c[2], 0.5 + 0.4 * u], 44);
        match b.style {
            2 => {
                // Frost: two counter-rotating rings with ice motes.
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.03, 0.0), gr * 0.78, 0.12, [0.72, 0.92, 1.0, 0.80], 6, 0.55, g.time * 1.6);
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.05, 0.0), gr * 0.50, 0.10, [0.90, 0.98, 1.0, 0.85], 6, 0.5, -g.time * 2.2);
                for k in 0..6 {
                    let a = k as f32 * 1.047 + g.time * 1.2;
                    add_glow(glow, gc + V3::new(a.cos() * gr * 0.9, 0.30, a.sin() * gr * 0.9), cam_r, cam_u, 0.30, [0.78, 0.95, 1.0, 0.75]);
                }
            }
            3 => {
                // Thunder: spiked ring and small crackles over the target.
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.04, 0.0), gr * 0.82, 0.16, [0.92, 0.86, 1.0, 0.85], 9, 0.5, g.time * 4.0);
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.06, 0.0), gr * 0.52, 0.12, [0.74, 0.62, 1.0, 0.85], 7, 0.45, -g.time * 5.0);
                let flick = 0.6 + 0.4 * (g.time * 40.0 + seed).sin();
                let pts = [gc + V3::new(0.0, 0.4, 0.0), gc + V3::new(gr * 0.22, 1.6 + 1.2 * (1.0 - u), gr * 0.16), gc + V3::new(-gr * 0.18, 3.4 + 2.2 * (1.0 - u), -gr * 0.12)];
                add_trail(glow, &pts, g.cam_pos, 0.30, [0.80, 0.68, 1.0, 0.75 * flick]);
                add_trail(glow, &pts, g.cam_pos, 0.12, [0.96, 0.92, 1.0, 0.9 * flick]);
            }
            4 => {
                // Golden fist: heavy crosshair ticks and a wide gold ring.
                for k in 0..4 {
                    let a = k as f32 * 1.571 + 0.785;
                    let pts = [gc + V3::new(a.cos() * gr * 1.12, 0.05, a.sin() * gr * 1.12), gc + V3::new(a.cos() * gr * 1.38, 0.05, a.sin() * gr * 1.38)];
                    add_trail(glow, &pts, g.cam_pos, 0.34, [1.0, 0.82, 0.42, 0.8]);
                }
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.03, 0.0), gr * 0.72, 0.14, [1.0, 0.86, 0.50, 0.85], 10, 0.55, g.time * 2.6);
            }
            6 => {
                // Fissure: dashed warning ring across the target.
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.04, 0.0), gr * 0.66, 0.14, [c[0] * 0.5 + 0.5, c[1] * 0.5 + 0.5, c[2] * 0.5 + 0.5, 0.80], 7, 0.4, g.time * 2.0);
            }
            _ => {
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.03, 0.0), gr * 0.68, 0.12, [c[0] * 0.5 + 0.5, c[1] * 0.5 + 0.5, c[2] * 0.5 + 0.5, 0.75], 8, 0.45, g.time * 3.0);
                add_ground_dash_ring(glow, gc + V3::new(0.0, 0.05, 0.0), gr * 0.45, 0.10, [1.0, 0.96, 0.84, 0.85], 8, 0.4, -g.time * 3.0);
            }
        }
        add_glow(glow, gc + V3::new(0.0, 0.6, 0.0), cam_r, cam_u, gr * 0.7, [c[0], c[1], c[2], 0.35 + 0.2 * u]);
        if b.style == 5 {
            continue; // Instant burst: there is no falling body.
        }
        // Falling body: high above at first, slams into the ring as the timer ends.
        let fall = 27.0 + 14.0 * b.big;
        let hgt = lead * fall;
        let body = gc + V3::new(0.0, 0.9 + hgt, 0.0);
        let size = 0.9 + 0.55 * b.big;
        match b.style {
            1 => {
                // Fireball: white-orange sphere with a long flame tail.
                let pulse = 1.0 + 0.08 * (g.time * 26.0).sin();
                add_octahedron(alpha, body, size * 0.62 * pulse, size * 0.86 * pulse, size * 0.62 * pulse, [1.0, 0.56, 0.16, 0.98]);
                add_glow(glow, body + V3::new(0.0, 0.2, 0.0), cam_r, cam_u, size * 5.4, [1.0, 0.44, 0.14, 0.32]);
                add_glow(glow, body, cam_r, cam_u, size * 2.4, [1.0, 0.82, 0.38, 0.58]);
                add_glow(glow, body, cam_r, cam_u, size * 1.0, [1.0, 0.97, 0.82, 0.80]);
                for k in 1..=6 {
                    let tp = body + V3::new(0.0, k as f32 * 1.10 * (0.6 + 0.25 * b.big), 0.0);
                    let f = k as f32 / 6.0;
                    add_glow(glow, tp, cam_r, cam_u, size * (2.3 - 1.4 * f), [1.0, 0.50 - 0.18 * f, 0.12, 0.34 * (1.0 - f) + 0.04]);
                }
                for k in 0..4 {
                    let a = k as f32 * 1.571 + g.time * 7.0;
                    add_glow(glow, body + V3::new(a.cos() * size * 0.9, (a.sin() * 0.6) * size, a.sin() * size * 0.9), cam_r, cam_u, size * 0.9, [1.0, 0.70, 0.26, 0.75]);
                }
            }
            2 => {
                // Ice orb: tall faceted crystal in blue-white light.
                add_octahedron(alpha, body, size * 0.52, size * 1.40, size * 0.52, [0.62, 0.90, 1.0, 0.96]);
                add_octahedron(alpha, body + V3::new(0.0, 0.2, 0.0), size * 0.26, size * 0.70, size * 0.26, [0.90, 0.98, 1.0, 0.95]);
                add_glow(glow, body, cam_r, cam_u, size * 4.6, [0.40, 0.76, 1.0, 0.32]);
                add_glow(glow, body, cam_r, cam_u, size * 1.9, [0.82, 0.96, 1.0, 0.60]);
                for k in 1..=5 {
                    let tp = body + V3::new(0.0, k as f32 * 1.1 * (0.6 + 0.3 * b.big), 0.0);
                    add_glow(glow, tp, cam_r, cam_u, size * (1.9 - 0.26 * k as f32), [0.55, 0.86, 1.0, 0.30 - 0.045 * k as f32]);
                }
                for k in 0..5 {
                    let a = k as f32 * 1.257 + g.time * 4.0;
                    add_glow(glow, body + V3::new(a.cos() * size * 1.1, (k as f32 * 1.1 - 2.2) * size * 0.6, a.sin() * size * 1.1), cam_r, cam_u, size * 0.42, [0.90, 0.98, 1.0, 0.85]);
                }
            }
            3 => {
                // Thunder ball: flickering violet-white core with forked arcs.
                let flick = 0.7 + 0.3 * (g.time * 44.0 + seed).sin();
                add_glow(glow, body, cam_r, cam_u, size * 5.2 * flick, [0.62, 0.46, 1.0, 0.34]);
                add_glow(glow, body, cam_r, cam_u, size * 2.2 * flick, [0.92, 0.86, 1.0, 0.62]);
                add_glow(glow, body, cam_r, cam_u, size * 0.95, [1.0, 1.0, 1.0, 0.85]);
                for k in 0..3 {
                    let a = k as f32 * 2.094 + g.time * 18.0;
                    let side = V3::new(a.cos(), 0.0, a.sin()) * (size * 1.3);
                    let pts = [body, body + side + V3::new(0.0, size * 0.5, 0.0), body + side * 0.4 - V3::new(0.0, size * 0.9, 0.0), body + V3::new(0.0, size * 1.9, 0.0)];
                    add_trail(glow, &pts, g.cam_pos, 0.24, [0.84, 0.76, 1.0, 0.85 * flick]);
                }
                for k in 1..=5 {
                    let tp = body + V3::new((((k * 37) % 5) as f32 - 2.0) * 0.22 * size, k as f32 * 1.125 * size, (((k * 53) % 5) as f32 - 2.0) * 0.20 * size);
                    add_glow(glow, tp, cam_r, cam_u, size * (1.6 - 0.2 * k as f32), [0.80, 0.70, 1.0, (0.36 - 0.05 * k as f32) * flick]);
                }
            }
            4 => {
                // Golden fist: bright sun-gold knuckle block with a blazing tail.
                let pulse = 1.0 + 0.06 * (g.time * 22.0).sin();
                add_octahedron(alpha, body, size * 0.86 * pulse, size * 0.80 * pulse, size * 0.86 * pulse, [1.0, 0.80, 0.34, 0.98]);
                add_octahedron(alpha, body + V3::new(0.0, -size * 0.45, 0.0), size * 0.92 * pulse, size * 0.34, size * 0.92 * pulse, [1.0, 0.90, 0.56, 0.97]);
                for k in 0..3 {
                    let ox = (k as f32 - 1.0) * size * 0.62;
                    add_glow(glow, body + V3::new(ox, -size * 0.72, 0.0), cam_r, cam_u, size * 0.44, [1.0, 0.95, 0.72, 0.9]);
                }
                add_glow(glow, body, cam_r, cam_u, size * 5.4, [1.0, 0.70, 0.24, 0.34]);
                add_glow(glow, body, cam_r, cam_u, size * 2.4, [1.0, 0.88, 0.52, 0.62]);
                for k in 1..=7 {
                    let tp = body + V3::new(0.0, k as f32 * 1.15 * (0.6 + 0.25 * b.big), 0.0);
                    let f = k as f32 / 7.0;
                    add_glow(glow, tp, cam_r, cam_u, size * (2.7 - 1.6 * f), [1.0, 0.80 - 0.18 * f, 0.34, 0.32 * (1.0 - f) + 0.04]);
                }
            }
            _ => {
                // Rock: the classic falling stone body.
                add_octahedron(alpha, body, size * 0.7, size, size * 0.7, [c[0] * 0.55 + 0.25, c[1] * 0.55 + 0.15, c[2] * 0.55 + 0.10, 0.96]);
                add_glow(glow, body + V3::new(0.0, 0.3, 0.0), cam_r, cam_u, size * 5.5, [c[0], c[1], c[2], 0.55]);
                add_glow(glow, body, cam_r, cam_u, size * 2.4, [1.0, 0.95, 0.82, 0.8]);
                for k in 1..=5 {
                    let tp = body + V3::new(0.0, k as f32 * 1.15 * (0.6 + 0.3 * b.big), 0.0);
                    add_glow(glow, tp, cam_r, cam_u, size * (2.6 - 0.35 * k as f32), [c[0], c[1], c[2], 0.5 - 0.08 * k as f32]);
                }
            }
        }
        // A thin pillar of light marks the landing spot.
        add_glow(glow, gc + V3::new(0.0, 2.2, 0.0), cam_r, cam_u, gr * 0.9, [c[0], c[1], c[2], 0.20 + 0.16 * u]);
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
/// Returns (opaque, alpha, glow, distant) so the preview can use the far-sky fog for distant geometry.
pub fn debug_frame_vertices(g: &Game) -> (Vec<WorldVertex>, Vec<WorldVertex>, Vec<WorldVertex>, Vec<WorldVertex>) {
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
    (opaque, alpha, glow, distant)
}
