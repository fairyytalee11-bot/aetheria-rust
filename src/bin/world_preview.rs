//! CPU preview of a 3D gameplay frame (world + sky + HUD). Desktop check only.

use aetheria::game::Game;
use aetheria::math::V3;
use aetheria::ui::{self, UiBatch};
use std::io::Write;

#[derive(Clone, Copy)]
struct WorldV {
    x: f32,
    y: f32,
    z: f32,
    col: [f32; 4],
    pos: [f32; 3],
    norm: [f32; 3],
    mat: f32,
    uv: [f32; 2],
}

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
    zbuf: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, px: vec![[0.0; 3]; w * h], zbuf: vec![1e9; w * h] }
    }
    fn blend(&mut self, x: usize, y: usize, c: [f32; 4]) {
        let d = &mut self.px[y * self.w + x];
        let a = c[3].clamp(0.0, 1.0);
        for k in 0..3 {
            d[k] = c[k] * a + d[k] * (1.0 - a);
        }
    }
    fn blend_add(&mut self, x: usize, y: usize, c: [f32; 4]) {
        let d = &mut self.px[y * self.w + x];
        let a = c[3].clamp(0.0, 1.0);
        for k in 0..3 {
            d[k] = (c[k] * a + d[k]).min(1.0);
        }
    }
    fn fill_tri(&mut self, p: [(f32, f32, f32, [f32; 4]); 3], depth_test: bool) {
        self.fill_tri_mode(p, depth_test, false);
    }
    fn fill_tri_mode(&mut self, p: [(f32, f32, f32, [f32; 4]); 3], depth_test: bool, additive: bool) {
        let depth_write = depth_test && !additive;
        let (x0, y0) = (p[0].0, p[0].1);
        let (x1, y1) = (p[1].0, p[1].1);
        let (x2, y2) = (p[2].0, p[2].1);
        let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
        if den.abs() < 1e-7 {
            return;
        }
        let minx = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let maxx = (x0.max(x1).max(x2).ceil() as usize).min(self.w);
        let miny = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let maxy = (y0.max(y1).max(y2).ceil() as usize).min(self.h);
        let eps = -1e-4;
        for y in miny..maxy {
            let py = y as f32 + 0.5;
            for x in minx..maxx {
                let pxf = x as f32 + 0.5;
                let w0 = ((y1 - y2) * (pxf - x2) + (x2 - x1) * (py - y2)) / den;
                let w1 = ((y2 - y0) * (pxf - x2) + (x0 - x2) * (py - y2)) / den;
                let w2 = 1.0 - w0 - w1;
                if w0 >= eps && w1 >= eps && w2 >= eps {
                    let z = p[0].2 * w0 + p[1].2 * w1 + p[2].2 * w2;
                    let idx = y * self.w + x;
                    if depth_test && z >= self.zbuf[idx] {
                        continue;
                    }
                    let col = [
                        p[0].3[0] * w0 + p[1].3[0] * w1 + p[2].3[0] * w2,
                        p[0].3[1] * w0 + p[1].3[1] * w1 + p[2].3[1] * w2,
                        p[0].3[2] * w0 + p[1].3[2] * w1 + p[2].3[2] * w2,
                        p[0].3[3] * w0 + p[1].3[3] * w1 + p[2].3[3] * w2,
                    ];
                    if depth_write {
                        self.zbuf[idx] = z;
                    }
                    if additive {
                        self.blend_add(x, y, col);
                    } else {
                        self.blend(x, y, col);
                    }
                }
            }
        }
    }
    /// Per-pixel shaded triangle: interpolates the world attributes and calls `f` for every pixel
    /// (mirrors the fragment shader, so procedural textures and the water/waterfall/portal branches
    /// look like the GPU pass instead of being linearly interpolated across vertices).
    fn fill_tri_px<F: Fn(V3, V3, [f32; 4], f32, [f32; 2]) -> [f32; 4]>(&mut self, p: &[WorldV; 3], depth_test: bool, additive: bool, f: &F) {
        let depth_write = depth_test && !additive;
        let (x0, y0) = (p[0].x, p[0].y);
        let (x1, y1) = (p[1].x, p[1].y);
        let (x2, y2) = (p[2].x, p[2].y);
        let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
        if den.abs() < 1e-7 {
            return;
        }
        let minx = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let maxx = (x0.max(x1).max(x2).ceil() as usize).min(self.w);
        let miny = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let maxy = (y0.max(y1).max(y2).ceil() as usize).min(self.h);
        let eps = -1e-4;
        for y in miny..maxy {
            let py = y as f32 + 0.5;
            for x in minx..maxx {
                let pxf = x as f32 + 0.5;
                let w0 = ((y1 - y2) * (pxf - x2) + (x2 - x1) * (py - y2)) / den;
                let w1 = ((y2 - y0) * (pxf - x2) + (x0 - x2) * (py - y2)) / den;
                let w2 = 1.0 - w0 - w1;
                if w0 >= eps && w1 >= eps && w2 >= eps {
                    let z = p[0].z * w0 + p[1].z * w1 + p[2].z * w2;
                    let idx = y * self.w + x;
                    if depth_test && z >= self.zbuf[idx] {
                        continue;
                    }
                    let mix3 = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| -> V3 {
                        V3::new(
                            a[0] * w0 + b[0] * w1 + c[0] * w2,
                            a[1] * w0 + b[1] * w1 + c[1] * w2,
                            a[2] * w0 + b[2] * w1 + c[2] * w2,
                        )
                    };
                    let pos = mix3(p[0].pos, p[1].pos, p[2].pos);
                    let norm = mix3(p[0].norm, p[1].norm, p[2].norm);
                    let mut col = [0.0f32; 4];
                    for k in 0..4 {
                        col[k] = p[0].col[k] * w0 + p[1].col[k] * w1 + p[2].col[k] * w2;
                    }
                    let mat = p[0].mat * w0 + p[1].mat * w1 + p[2].mat * w2;
                    let uv = [
                        p[0].uv[0] * w0 + p[1].uv[0] * w1 + p[2].uv[0] * w2,
                        p[0].uv[1] * w0 + p[1].uv[1] * w1 + p[2].uv[1] * w2,
                    ];
                    let out = f(pos, norm, col, mat, uv);
                    if depth_write {
                        self.zbuf[idx] = z;
                    }
                    if additive {
                        self.blend_add(x, y, out);
                    } else {
                        self.blend(x, y, out);
                    }
                }
            }
        }
    }
    fn draw_ui(&mut self, verts: &[ui::UiVertex]) {
        for t in verts.chunks_exact(3) {
            self.fill_tri(
                [(t[0].x, t[0].y, 0.0, t[0].color), (t[1].x, t[1].y, 0.0, t[1].color), (t[2].x, t[2].y, 0.0, t[2].color)],
                false,
            );
        }
    }
    fn write_ppm(&self, path: &str) {
        let mut out = Vec::with_capacity(self.w * self.h * 3 + 32);
        out.extend_from_slice(format!("P6\n{} {}\n255\n", self.w, self.h).as_bytes());
        for p in &self.px {
            for c in p {
                out.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        std::fs::File::create(path).unwrap().write_all(&out).unwrap();
    }
}

// ---- CPU mirrors of the world shader textures (for desktop previews only) ----
fn hashv(x: f32, y: f32) -> f32 {
    ((x * 127.1 + y * 311.7).sin() * 43758.5453).rem_euclid(1.0)
}
fn vnoise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (mut fx, mut fy) = (x - ix, y - iy);
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    let a = hashv(ix, iy);
    let b = hashv(ix + 1.0, iy);
    let c = hashv(ix, iy + 1.0);
    let d = hashv(ix + 1.0, iy + 1.0);
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}
fn fbm(mut x: f32, mut y: f32) -> f32 {
    let mut a = 0.5f32;
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    for _ in 0..4 {
        s += a * vnoise(x, y);
        n += a;
        a *= 0.5;
        let nx = x * 2.03 + 11.7;
        let ny = y * 2.03 + 7.3;
        x = nx;
        y = ny;
    }
    s / n
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn tex_ground(u: f32, v: f32) -> [f32; 3] {
    let n = fbm(u * 8.0, v * 8.0);
    let g = fbm(u * 64.0, v * 64.0);
    let s = fbm(u * 96.0, v * 12.0).max(fbm(u * 12.0, v * 96.0));
    let blade = if s > 0.66 { 0.10 } else { 0.0 };
    let pb = fbm(u * 32.0, v * 32.0);
    let peb = if pb > 0.72 { (pb - 0.72) * 1.4 } else { 0.0 };
    let l = 0.74 + (n - 0.5) * 0.80 + (g - 0.5) * 0.45 + blade * 1.0 + peb * 0.6;
    [l, l * (1.01 + blade * 0.08), l * 0.94]
}
fn tex_masonry(u: f32, v: f32) -> [f32; 3] {
    let rows = 8.0f32;
    let row = (v * rows).floor();
    let by = v * rows - row;
    let cx = u * 4.0 + (row % 2.0) * 0.5;
    let col = cx.floor();
    let bx = cx - col;
    let w = (fbm(u * 24.0, v * 24.0) - 0.5) * 0.06;
    let ex = bx.min(1.0 - bx) + w;
    let ey = by.min(1.0 - by) * 0.5 + w;
    let mortar = ex < 0.035 || ey < 0.035;
    let tone = 0.74 + hashv(col.rem_euclid(4.0), row) * 0.24;
    let n = fbm(u * 32.0, v * 32.0);
    let pit = if fbm(u * 64.0, v * 64.0) > 0.7 { 0.86 } else { 1.0 };
    let bevel = if by < 0.14 { 1.10 } else if by > 0.84 { 0.84 } else if bx < 0.07 { 1.06 } else if bx > 0.93 { 0.88 } else { 1.0 };
    let moss = if fbm(u * 5.0, v * 5.0) > 0.62 && (mortar || by > 0.75) { 1.0 } else { 0.0 };
    let l = if mortar { 0.48 + n * 0.08 } else { tone * (0.82 + 0.2 * n) * bevel * pit };
    [l * lerp(1.0, 0.84, moss), l * 0.98, l * lerp(0.94, 0.72, moss)]
}
fn tex_shingle(u: f32, v: f32) -> [f32; 3] {
    let rows = 10.0f32;
    let row = (v * rows).floor();
    let by = v * rows - row;
    let cx = u * 8.0 + (row % 2.0) * 0.5;
    let col = cx.floor();
    let bx = cx - col;
    let rnd = if by > 0.72 { ((bx - 0.5).abs() * 2.0).powi(2) * 0.28 } else { 0.0 };
    let gap = bx < 0.05 || by > 0.93 - rnd;
    let l = if gap { 0.42 } else { (0.74 + hashv(col.rem_euclid(8.0), row) * 0.24) * (0.80 + by * 0.32) * (0.92 + fbm(u * 40.0, v * 40.0) * 0.16) };
    [l, l * 0.97, l * 0.94]
}
fn tex_plaster(u: f32, v: f32) -> [f32; 3] {
    let n = fbm(u * 6.0, v * 6.0);
    let g = fbm(u * 80.0, v * 80.0);
    let crack = if 1.0 - (fbm(u * 9.0, v * 9.0) * 2.0 - 1.0).abs() > 0.965 { 0.80 } else { 1.0 };
    let l = (0.88 + (n - 0.5) * 0.40 + (g - 0.5) * 0.22) * crack;
    [l, l * 0.985, l * 0.95]
}
fn tex_wood(u: f32, v: f32) -> [f32; 3] {
    let n = fbm(u * 12.0, v * 3.0);
    let n2 = fbm(u * 48.0, v * 6.0);
    let plank = if (u * 4.0).rem_euclid(1.0) < 0.04 { 0.6 } else { 1.0 };
    let l = (0.60 + n * 0.45 - if n2 > 0.62 { 0.18 } else { 0.0 }) * plank;
    [l, l * 0.96, l * 0.90]
}
fn tex_rock(u: f32, v: f32) -> [f32; 3] {
    let n = fbm(u * 6.0, v * 6.0);
    let r = 1.0 - (fbm(u * 10.0, v * 10.0) * 2.0 - 1.0).abs();
    let crack = if r > 0.93 { 0.5 } else { 1.0 };
    let l = (0.62 + n * 0.42) * crack;
    [l, l * 0.98, l * 0.95]
}
fn tex_leaf(u: f32, v: f32) -> [f32; 3] {
    let n = fbm(u * 16.0, v * 16.0);
    let g = fbm(u * 48.0, v * 48.0);
    let l = 0.72 + n * 0.30 + (g - 0.5) * 0.20;
    [l, l, l * 0.96]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).map(|s| s.as_str()).unwrap_or("dist/world.ppm");
    let tod: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.72);
    let w = 900usize;
    let h = 420usize;
    let mut g = Game::new(None);
    g.resize(w as f32, h as f32);
    g.set_title_seed(3);
    g.start_new_world();
    g.time_of_day = tod;
    let px: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(29.0);
    let pz: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(26.0);
    let yaw: f32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0.4);
    let pitch: f32 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(0.12);
    g.player.pos = V3::new(px, aetheria::world::floor_at(px, pz) + 0.05, pz);
    for _ in 0..5 {
        g.update(0.016);
    }
    g.cam_yaw = yaw;
    g.cam_pitch = pitch;
    g.update(0.016);
    // Optional "fx" argument: start a sword swing so the trail, burst and ring show in the frame.
    if args.get(7).map(|s| s.as_str()) == Some("fx") {
        let hit = ui::game_buttons(g.w, g.h, 2).into_iter().find(|h| h.btn == ui::Btn::Attack).unwrap();
        g.pointer_down(5, hit.cx(), hit.cy());
        for _ in 0..7 {
            g.update(0.016);
        }
    }

    let mut cv = Canvas::new(w, h);
    // sky
    let mut sky = UiBatch::new();
    g.build_sky(&mut sky);
    cv.draw_ui(&sky.v);
    let sky_len = sky.v.len();

    // world
    let (opaque, alpha, glow) = aetheria::render::debug_frame_vertices(&g);
    let pal = g.sky;
    let vp = g.view_proj;
    let cam = g.cam_pos;
    let (fog0, fog1) = g.fog_range();
    let cull_grass = g.grass_dist;
    let cull_detail = g.detail_dist;
    let project = |p: V3| -> Option<(f32, f32, f32)> {
        let c = vp.transform(p);
        if c[3] <= 0.01 {
            return None;
        }
        let x = (c[0] / c[3] * 0.5 + 0.5) * w as f32;
        let y = (1.0 - (c[1] / c[3] * 0.5 + 0.5)) * h as f32;
        Some((x, y, c[3]))
    };
    let tm = g.time;
    let shade = |pos: V3, norm: V3, c: [f32; 4], mat: f32, uv: [f32; 2]| -> [f32; 4] {
        // Distance culling for grass (13) and detail (14): mirror the fragment shader discard.
        let horiz = ((pos.x - cam.x).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
        if mat > 12.5 && mat < 13.5 && horiz > cull_grass {
            return [0.0, 0.0, 0.0, 0.0];
        }
        if mat > 13.5 && mat < 14.5 && horiz > cull_detail {
            return [0.0, 0.0, 0.0, 0.0];
        }
        // Unlit, water, waterfall and portal materials mirror the GLSL branches.
        if mat > 7.5 && mat < 9.5 {
            return c;
        }
        if mat > 9.5 && mat < 10.5 {
            let (px, pz) = (pos.x, pos.z);
            let a1 = px * 0.31 + tm * 1.3;
            let a2 = pz * 0.27 - tm * 1.1;
            let a3 = (px + pz) * 0.52 + tm * 1.9;
            let a4 = (px - pz * 1.3) * 0.9 - tm * 2.4;
            let dx = a1.cos() * 0.31 + a3.cos() * 0.52 + a4.cos() * 0.9;
            let dz = a2.cos() * 0.27 + a3.cos() * 0.52 - a4.cos() * 1.17;
            let n = V3::new(dx * -0.1, 1.0, dz * -0.1).norm();
            let vv = (cam - pos).norm();
            let fres = (1.0 - n.dot(vv).clamp(0.0, 1.0)).max(0.0).powf(4.0);
            let hh = (pal.sun_dir + vv).norm();
            let spec = n.dot(hh).max(0.0).powf(90.0);
            let m = (a3.sin() * 0.5 + 0.5) * 0.6;
            let basec = [lerp(0.055, 0.227, m), lerp(0.228, 0.604, m), lerp(0.353, 0.690, m)];
            let skyref = [lerp(pal.fog[0], 0.56, 0.55), lerp(pal.fog[1], 0.71, 0.55), lerp(pal.fog[2], 0.88, 0.55)];
            let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
            let mut f = ((dist - fog0) / (fog1 - fog0)).clamp(0.0, 1.0);
            f = f * f * (3.0 - 2.0 * f);
            let mut out = [0.0f32; 3];
            for k in 0..3 {
                let v = lerp(basec[k], skyref[k], fres * 0.85) + pal.sun_color[k] * spec * 2.0;
                out[k] = v * (1.0 - f) + pal.fog[k] * f;
            }
            return [out[0], out[1], out[2], (0.74 + fres * 0.24).clamp(0.0, 0.96)];
        }
        if mat > 10.5 && mat < 11.5 {
            let (u, v) = (uv[0], uv[1]);
            let streak = (v * 7.0 - tm * 1.9 + (u * 31.0 + tm * 0.4).sin() * 0.8).rem_euclid(1.0);
            let edge = sstep(0.0, 0.28, u) * sstep(0.0, 0.28, 1.0 - u);
            let s = (u * 46.0 + tm * 0.4).sin() * 0.5 + 0.6;
            let fall = sstep(0.0, 0.06, v) * (1.0 - sstep(0.80, 1.0, v) * 0.5);
            let k = (streak * 0.6 + 0.4) * s * edge * fall;
            return [0.75 * k * c[0], 0.92 * k * c[1], 1.0 * k * c[2], edge * 0.85 * c[3]];
        }
        if mat > 14.5 {
            // crystal: fresnel rim, sun glint and a slow inner pulse
            let vv = (cam - pos).norm();
            let nl = (norm.x * norm.x + norm.y * norm.y + norm.z * norm.z).sqrt();
            let n = V3::new(norm.x / nl, norm.y / nl, norm.z / nl);
            let ndv = n.dot(vv).clamp(0.0, 1.0);
            let fres = (1.0 - ndv).max(0.0).powf(2.4);
            let hh = (pal.sun_dir + vv).norm();
            let spec = n.dot(hh).max(0.0).powf(42.0);
            let pulse = 0.86 + 0.14 * (tm * 1.7 + pos.x * 0.31 + pos.z * 0.27).sin();
            let diff = (n.x * pal.sun_dir.x + n.y * pal.sun_dir.y + n.z * pal.sun_dir.z).max(0.0) * 0.5 + 0.5;
            let facet = 0.88 + 0.12 * (pos.x * 0.9 + pos.y * 1.3 + pos.z * 0.7).sin();
            let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
            let mut f = ((dist - fog0) / (fog1 - fog0)).clamp(0.0, 1.0);
            f = f * f * (3.0 - 2.0 * f);
            let mut out = [0.0f32; 3];
            for k in 0..3 {
                let mut v = c[k] * (0.58 + 0.52 * diff) * pulse;
                v += [0.70, 0.94, 1.0][k] * fres * 0.62 * pulse;
                v += pal.sun_color[k] * spec * 0.95;
                v *= facet;
                out[k] = v * (1.0 - f * 0.55) + pal.fog[k] * (f * 0.55);
            }
            return [out[0], out[1], out[2], c[3]];
        }
        if mat > 11.5 && mat < 12.5 {
            let p = (uv[0] * 2.0 - 1.0, uv[1] * 2.0 - 1.0);
            let r = (p.0 * p.0 + p.1 * p.1).sqrt();
            let rot = tm * 1.2;
            let (sr, cr) = rot.sin_cos();
            let q = (p.0 * cr - p.1 * sr, p.0 * sr + p.1 * cr);
            let sw = (q.0 * 7.0 + r * 10.0 - tm * 3.0).sin() * 0.5 + 0.5;
            let edge = 1.0 - sstep(0.6, 1.0, r);
            let ring = sstep(0.72, 0.82, r) * (1.0 - sstep(0.88, 0.98, r));
            let k = edge * 0.9 + ring * 2.0;
            let al = (edge * (sw * 0.5 + 0.5) + ring).clamp(0.0, 1.0);
            return [
                lerp(0.2, 0.95, sw) * k * c[0],
                lerp(0.5, 0.5, sw) * k * c[1],
                lerp(1.0, 1.0, sw) * k * c[2],
                al * c[3],
            ];
        }
        let mut col = [c[0], c[1], c[2]];
        let nl = (norm.x * norm.x + norm.y * norm.y + norm.z * norm.z).sqrt();
        if nl > 0.05 {
            let n = V3::new(norm.x / nl, norm.y / nl, norm.z / nl);
            let d = (n.x * pal.sun_dir.x + n.y * pal.sun_dir.y + n.z * pal.sun_dir.z).max(0.0);
            let wr = ((n.x * pal.sun_dir.x + n.y * pal.sun_dir.y + n.z * pal.sun_dir.z) * 0.6 + 0.4).max(0.0);
            let sky = 0.5 + 0.5 * n.y;
            let am = 0.70 + 0.30 * sky;
            for k in 0..3 {
                let amb = pal.ambient[k] * am * 0.94;
                let bounce = [0.10, 0.07, 0.03][k] * (1.0 - sky) * pal.sun_color[k];
                let lit = col[k] * (amb + pal.sun_color[k] * (d * 0.70 + wr * 0.22) + bounce);
                col[k] = lit.max(c[k] * 0.30);
            }
            // grain
            let q = ((pos.x - cam.x) * 0.55 + (pos.y - cam.y) * 0.31, (pos.z - cam.z) * 0.55 + (pos.y - cam.y) * 0.17);
            let hash = |x: f32, y: f32| -> f32 { (((x * 12.9898 + y * 78.233).sin() * 43758.5453).fract()).abs() };
            let g1 = hash(q.0.floor(), q.1.floor());
            let gm = 0.86 + 0.28 * g1;
            for k in 0..3 {
                col[k] *= gm;
            }
        }
        // World-projected UVs and the matched procedural texture.
        let an = [norm.x.abs(), norm.y.abs(), norm.z.abs()];
        let (u, v) = if an[1] >= an[0] && an[1] >= an[2] {
            (pos.x * 0.30, pos.z * 0.30)
        } else if an[0] >= an[2] {
            (pos.z * 0.30, pos.y * 0.30)
        } else {
            (pos.x * 0.30, pos.y * 0.30)
        };
        let tex = if mat > 0.5 && mat < 1.5 {
            tex_ground(u, v)
        } else if mat > 1.5 && mat < 2.5 {
            tex_masonry(u, v)
        } else if mat > 2.5 && mat < 3.5 {
            tex_shingle(u, v)
        } else if mat > 3.5 && mat < 4.5 {
            tex_plaster(u, v)
        } else if mat > 4.5 && mat < 5.5 {
            tex_wood(u, v)
        } else if mat > 5.5 && mat < 6.5 {
            tex_rock(u, v)
        } else if (mat > 6.5 && mat < 7.5) || (mat > 12.5 && mat < 13.5) {
            tex_leaf(u, v)
        } else {
            [1.0, 1.0, 1.0]
        };
        for k in 0..3 {
            col[k] *= tex[k] * 1.34;
        }
        let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
        let mut f = ((dist - fog0) / (fog1 - fog0)).clamp(0.0, 1.0);
        f = f * f * (3.0 - 2.0 * f);
        for k in 0..3 {
            col[k] = col[k] * (1.0 - f) + pal.fog[k] * f;
        }
        [col[0], col[1], col[2], c[3]]
    };
    let make = |t: &[aetheria::mesh::WorldVertex]| -> Option<[WorldV; 3]> {
        // Skip triangles that the GPU shader would discard (grass / detail distance).
        let mv = t[0].mat;
        let dxz = ((t[0].pos[0] - cam.x).powi(2) + (t[0].pos[2] - cam.z).powi(2)).sqrt();
        if mv > 12.5 && mv < 13.5 && dxz > cull_grass {
            return None;
        }
        if mv > 13.5 && mv < 14.5 && dxz > cull_detail {
            return None;
        }
        let mut out = [WorldV { x: 0.0, y: 0.0, z: 0.0, col: [0.0; 4], pos: [0.0; 3], norm: [0.0; 3], mat: 0.0, uv: [0.0; 2] }; 3];
        for k in 0..3 {
            let v = &t[k];
            let (x, y, z) = project(V3::new(v.pos[0], v.pos[1], v.pos[2]))?;
            out[k] = WorldV { x, y, z, col: v.color, pos: v.pos, norm: v.norm, mat: v.mat, uv: v.uv };
        }
        Some(out)
    };
    for t in opaque.chunks_exact(3) {
        if let Some(p) = make(t) {
            cv.fill_tri_px(&p, true, false, &shade);
        }
    }
    for t in alpha.chunks_exact(3) {
        if let Some(p) = make(t) {
            cv.fill_tri_px(&p, true, false, &shade);
        }
    }
    for t in glow.chunks_exact(3) {
        if let Some(p) = make(t) {
            cv.fill_tri_px(&p, true, true, &shade);
        }
    }
    let _ = (sky_len, alpha.len());

    // HUD over the world
    let mut hud = UiBatch::new();
    g.build_ui(&mut hud);
    cv.draw_ui(&hud.v[..]);
    let _ = sky_len;
    let _ = alpha.len();
    cv.write_ppm(out);
    println!("wrote {} ({} opaque, {} alpha, {} glow verts)", out, opaque.len(), alpha.len(), glow.len());
}
