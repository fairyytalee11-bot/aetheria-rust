//! CPU preview of a 3D gameplay frame (world + sky + HUD). Desktop check only.

use aetheria::game::{Attack, Boom, EKind, Enemy, Game, MagicFx};
use aetheria::math::{Mat4, V2, V3};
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
            self.fill_tri_tex([
                (t[0].x, t[0].y, t[0].u, t[0].v, t[0].color),
                (t[1].x, t[1].y, t[1].u, t[1].v, t[1].color),
                (t[2].x, t[2].y, t[2].u, t[2].v, t[2].color),
            ]);
        }
    }
    /// Textured UI triangle: multiplies the interpolated tint by the atlas sample.
    fn fill_tri_tex(&mut self, p: [(f32, f32, f32, f32, [f32; 4]); 3]) {
        let (x0, y0) = (p[0].0, p[0].1);
        let (x1, y1) = (p[1].0, p[1].1);
        let (x2, y2) = (p[2].0, p[2].1);
        let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
        if den.abs() < 1e-7 {
            return;
        }
        let flat = p[0].2 == p[1].2 && p[1].2 == p[2].2 && p[0].3 == p[1].3 && p[1].3 == p[2].3;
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
                    let mut col = [
                        p[0].4[0] * w0 + p[1].4[0] * w1 + p[2].4[0] * w2,
                        p[0].4[1] * w0 + p[1].4[1] * w1 + p[2].4[1] * w2,
                        p[0].4[2] * w0 + p[1].4[2] * w1 + p[2].4[2] * w2,
                        p[0].4[3] * w0 + p[1].4[3] * w1 + p[2].4[3] * w2,
                    ];
                    if !flat {
                        let u = p[0].2 * w0 + p[1].2 * w1 + p[2].2 * w2;
                        let v = p[0].3 * w0 + p[1].3 * w1 + p[2].3 * w2;
                        let tex = aetheria::assets::sample(u, v);
                        for k in 0..4 {
                            col[k] *= tex[k];
                        }
                    }
                    self.blend(x, y, col);
                }
            }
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
    let n = vnoise(u * 5.0, v * 5.0);
    let m = vnoise(u * 15.5, v * 15.5);
    let s = vnoise(u * 16.0 + v * 5.0, v * 2.2 - u * 1.2);
    let blade = if s > 0.66 { 0.09 } else { 0.0 };
    let l = 0.80 + (n - 0.5) * 0.40 + (m - 0.5) * 0.34 + blade;
    let t = (n * 1.4 - 0.2).clamp(0.0, 1.0);
    [lerp(0.90, 1.10, t) * l, lerp(1.04, 1.02, t) * l, lerp(0.96, 0.88, t) * l]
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
    let mode0 = args.get(1).cloned().unwrap_or_default();
    let showcase = mode0.starts_with("models") || mode0.starts_with("mobs") || mode0.starts_with("casts") || mode0.starts_with("poses");
    let out_owned = if showcase { args.get(2).cloned().unwrap_or_else(|| "dist/showcase.ppm".to_string()) } else { args.get(1).cloned().unwrap_or_else(|| "dist/world.ppm".to_string()) };
    let out = out_owned.as_str();
    let tod: f32 = if showcase { args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.42) } else { args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.72) };
    let w = 900usize;
    let h = 420usize;
    let mut g = Game::new(None);
    g.resize(w as f32, h as f32);
    g.set_title_seed(3);
    g.start_new_world();
    g.time_of_day = tod;
    if showcase {
        let sx: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(88.0);
        let sz: f32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(88.0);
        setup_showcase(&mut g, &mode0, sx, sz);
    } else {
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
        // "terra" mode: craters, a charge sigil, pending casts and every magic fx kind,
        // laid out in a fan in front of the camera.
        if mode0 == "terra" {
            let fw = (yaw.sin(), yaw.cos());
            let rt = (yaw.cos(), -yaw.sin());
            // Push the whole fan forward and wider so the third-person camera is not inside it.
            let at = |d: f32, s: f32| {
                let d = 5.0 + d * 1.25;
                let s = s * 1.4;
                (px + fw.0 * d + rt.0 * s, pz + fw.1 * d + rt.1 * s)
            };
            let gy = |d: f32, s: f32| {
                let (x, z) = at(d, s);
                aetheria::world::floor_at(x, z)
            };
            let (c1x, c1z) = at(5.5, -2.5);
            aetheria::world::add_deform(c1x, c1z, 4.0, -2.4, "fire");
            let (c2x, c2z) = at(6.0, 6.0);
            aetheria::world::add_deform(c2x, c2z, 3.4, -1.8, "frost");
            let (c3x, c3z) = at(9.5, 9.5);
            aetheria::world::add_deform(c3x, c3z, 3.0, 1.6, "earth");
            // Classic magic fx.
            let (p0x, p0z) = at(6.5, -7.0);
            g.magic_fx.push(MagicFx { kind: 0, pos: V3::new(p0x, gy(6.5, -7.0) + 0.1, p0z), t: 0.25, life: 0.6, color: [1.0, 0.45, 0.2, 1.0], m: 0.8 });
            let (p1x, p1z) = at(10.5, 13.0);
            g.magic_fx.push(MagicFx { kind: 1, pos: V3::new(p1x, gy(10.5, 13.0) + 0.05, p1z), t: 0.3, life: 1.6, color: [0.35, 0.18, 0.62, 1.0], m: 1.8 });
            let (p2x, p2z) = at(10.5, 2.0);
            g.magic_fx.push(MagicFx { kind: 2, pos: V3::new(p2x, gy(10.5, 2.0) + 0.06, p2z), t: 0.14, life: 0.74, color: [0.45, 0.70, 1.0, 1.0], m: 3.0 });
            let (p3x, p3z) = at(15.0, -13.0);
            g.magic_fx.push(MagicFx { kind: 3, pos: V3::new(p3x, gy(15.0, -13.0) + 0.18, p3z), t: 0.04, life: 0.50, color: [0.78, 0.66, 1.0, 1.0], m: 12.0 });
            // New skill cast visuals.
            let (s1x, s1z) = at(8.5, -4.5);
            g.magic_fx.push(MagicFx { kind: 4, pos: V3::new(s1x, gy(8.5, -4.5) + 0.06, s1z), t: 0.30, life: 1.0, color: [0.85, 0.68, 0.42, 1.0], m: 5.0 });
            let (s2x, s2z) = at(8.5, 5.0);
            g.magic_fx.push(MagicFx { kind: 5, pos: V3::new(s2x, gy(8.5, 5.0) + 0.06, s2z), t: 0.30, life: 0.95, color: [0.70, 0.92, 1.0, 1.0], m: 5.2 });
            let (s3x, s3z) = at(17.0, 8.5);
            g.magic_fx.push(MagicFx { kind: 6, pos: V3::new(s3x, gy(17.0, 8.5) + 0.05, s3z), t: 0.42, life: 1.25, color: [0.74, 0.62, 1.0, 1.0], m: 5.0 });
            let (s4x, s4z) = at(16.5, -9.5);
            g.magic_fx.push(MagicFx { kind: 7, pos: V3::new(s4x, gy(16.5, -9.5) + 0.06, s4z), t: 0.20, life: 0.80, color: [1.0, 0.52, 0.18, 1.0], m: 5.0 });
            let (s5x, s5z) = at(13.5, -2.0);
            g.magic_fx.push(MagicFx { kind: 8, pos: V3::new(s5x, gy(13.5, -2.0) + 0.06, s5z), t: 0.20, life: 0.80, color: [1.0, 0.78, 0.36, 1.0], m: 5.5 });
            let (s6x, s6z) = at(18.0, 1.0);
            g.magic_fx.push(MagicFx { kind: 9, pos: V3::new(s6x, gy(18.0, 1.0), s6z), t: 0.9, life: 2.9, color: [1.0, 0.42, 0.16, 1.0], m: 3.0 });
            // Pending casts with falling bodies.
            let (b0x, b0z) = at(9.5, 1.2);
            g.booms.push(Boom { pos: V3::new(b0x, gy(9.5, 1.2) + 0.18, b0z), t: 0.6, radius: 4.0, dmg: 0.0, knock: 0.0, slow: 0.0, color: [1.0, 0.45, 0.2, 1.0], big: 1.0, style: 1 });
            let (b1x, b1z) = at(13.0, 11.5);
            g.booms.push(Boom { pos: V3::new(b1x, gy(13.0, 11.5) + 0.18, b1z), t: 0.55, radius: 4.5, dmg: 0.0, knock: 0.0, slow: 0.0, color: [0.80, 0.62, 0.38, 1.0], big: 1.6, style: 4 });
            let (b2x, b2z) = at(19.0, -4.5);
            g.booms.push(Boom { pos: V3::new(b2x, gy(19.0, -4.5) + 0.18, b2z), t: 0.75, radius: 3.2, dmg: 0.0, knock: 0.0, slow: 0.0, color: [0.45, 0.82, 1.0, 1.0], big: 1.2, style: 2 });
            let (b3x, b3z) = at(20.0, 5.0);
            g.booms.push(Boom { pos: V3::new(b3x, gy(20.0, 5.0) + 0.18, b3z), t: 0.95, radius: 3.6, dmg: 0.0, knock: 0.0, slow: 0.0, color: [0.70, 0.58, 1.0, 1.0], big: 1.3, style: 3 });
            g.charge = Some((1usize, 1usize, 0.8));
            g.player.attack = Some(Attack { kind: 8, t: 0.12, dur: 1e9, hit_t: 1e9, hit_done: false });
            g.update(0.016);
        }
        // Optional "fx" argument: start a sword swing so the trail, burst and ring show in the frame.
        if args.get(7).map(|s| s.as_str()) == Some("fx") {
            let hit = ui::game_buttons(g.w, g.h, 2).into_iter().find(|h| h.btn == ui::Btn::Attack).unwrap();
            g.pointer_down(5, hit.cx(), hit.cy());
            for _ in 0..7 {
                g.update(0.016);
            }
        }
    }

    let mut cv = Canvas::new(w, h);
    // sky
    let mut sky = UiBatch::new();
    g.build_sky(&mut sky);
    cv.draw_ui(&sky.v);
    let sky_len = sky.v.len();

    // world
    let (opaque, alpha, glow, distant) = aetheria::render::debug_frame_vertices(&g);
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
    let shade_with = |fog0: f32, fog1: f32| {
    move |pos: V3, norm: V3, c: [f32; 4], mat: f32, uv: [f32; 2]| -> [f32; 4] {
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
            let edge = sstep(0.0, 0.32, u) * sstep(0.0, 0.32, 1.0 - u);
            let s = (u * 46.0 + tm * 0.4).sin() * 0.5 + 0.6;
            let fall = sstep(0.0, 0.07, v) * (1.0 - sstep(0.22, 0.80, v) * 0.95);
            let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
            let near = 1.0 - sstep(180.0, 420.0, dist);
            let k = (streak * 0.60 + 0.40) * s * edge * fall * near;
            return [0.76 * k * c[0], 0.92 * k * c[1], 1.0 * k * c[2], edge * fall * near * 0.80 * c[3]];
        }
        if mat > 15.5 {
            // characters: soft wrap light with a cool sky rim, no ground grain
            let nl = (norm.x * norm.x + norm.y * norm.y + norm.z * norm.z).sqrt();
            let n = V3::new(norm.x / nl, norm.y / nl, norm.z / nl);
            let vv = (cam - pos).norm();
            let rim = (1.0 - n.dot(vv).clamp(0.0, 1.0)).max(0.0).powf(2.2);
            let sd = n.x * pal.sun_dir.x + n.y * pal.sun_dir.y + n.z * pal.sun_dir.z;
            let diff = sd.max(0.0);
            let wrap = (sd * 0.55 + 0.45).max(0.0);
            let sky = 0.5 + 0.5 * n.y;
            let am = lerp(0.80, 1.0, sky) * 1.04;
            let rimc = [0.60f32, 0.72, 0.96];
            let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
            let mut f = ((dist - fog0) / (fog1 - fog0)).clamp(0.0, 1.0);
            f = f * f * (3.0 - 2.0 * f);
            let mut out = [0.0f32; 3];
            for k in 0..3 {
                let mut v = c[k] * (pal.ambient[k] * am * 0.92 + pal.sun_color[k] * (diff * 0.60 + wrap * 0.34));
                v += (rimc[k] * 0.42 + pal.sun_color[k] * 0.25) * rim * 0.34;
                v = v.max(c[k] * 0.32);
                out[k] = v * (1.0 - f) + pal.fog[k] * f;
            }
            return [out[0], out[1], out[2], c[3]];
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
            // grain (terrain uses its own map, like the shader)
            if mat < 0.5 || mat > 1.5 {
                let q = ((pos.x - cam.x) * 0.55 + (pos.y - cam.y) * 0.31, (pos.z - cam.z) * 0.55 + (pos.y - cam.y) * 0.17);
                let hash = |x: f32, y: f32| -> f32 { (((x * 12.9898 + y * 78.233).sin() * 43758.5453).fract()).abs() };
                let g1 = hash(q.0.floor(), q.1.floor());
                let gm = 0.86 + 0.28 * g1;
                for k in 0..3 {
                    col[k] *= gm;
                }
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
        if mat > 0.5 && mat < 1.5 {
            let cs = vnoise(pos.x * 0.011 + tm * 0.040, pos.z * 0.011 + tm * 0.018);
            let mul = (1.0 - 0.22 * sstep(0.50, 0.80, cs)) * 0.96;
            for k in 0..3 {
                col[k] *= mul;
            }
        }
        let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
        let mut f = ((dist - fog0) / (fog1 - fog0)).clamp(0.0, 1.0);
        f = f * f * (3.0 - 2.0 * f);
        for k in 0..3 {
            col[k] = col[k] * (1.0 - f) + pal.fog[k] * f;
        }
        [col[0], col[1], col[2], c[3]]
    }
    };
    let shade = shade_with(fog0, fog1);
    let shade_far = shade_with(700.0, 2600.0);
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
    // Distant sky islands use the far-sky fog (700..2600 m) like the device pass.
    for t in distant.chunks_exact(3) {
        if let Some(p) = make(t) {
            cv.fill_tri_px(&p, true, false, &shade_far);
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

    // HUD over the world (skipped in model showcase frames)
    let showcase = std::env::args().nth(1).map(|m| m.starts_with("models") || m.starts_with("mobs") || m.starts_with("casts") || m.starts_with("poses")).unwrap_or(false);
    if !showcase {
        let mut hud = UiBatch::new();
        g.build_ui(&mut hud);
        cv.draw_ui(&hud.v[..]);
    }
    let _ = sky_len;
    let _ = alpha.len();
    cv.write_ppm(out);
    println!("wrote {} ({} opaque, {} alpha, {} glow verts)", out, opaque.len(), alpha.len(), glow.len());
}

// ---- model showcase scenes (desktop previews for characters and wildlife) ----

fn showcase_row(g: &mut Game, cx: f32, cz: f32, list: &[(usize, f32)], dz: f32) -> f32 {
    let widths: Vec<f32> = list.iter().map(|(si, _)| aetheria::mobs::SPECIES[*si].size * 0.9 + 0.35).collect();
    let total: f32 = widths.iter().sum();
    let mut cur = cx - total * 0.5;
    let pi = std::f32::consts::PI;
    for (i, (si, dy)) in list.iter().enumerate() {
        let x = cur + widths[i] * 0.5;
        cur += widths[i];
        let z = cz + (i % 2) as f32 * dz;
        let y = aetheria::world::floor_at(x, z) + *dy;
        let mut rnd = || 0.37f32;
        let mut m = aetheria::mobs::spawn(*si, x, z, y, &mut rnd);
        m.yaw = pi;
        m.phase = 0.7 + i as f32 * 0.83;
        m.scale = aetheria::mobs::SPECIES[*si].size;
        m.st = aetheria::mobs::ST_CHASE;
        m.pos.y = y;
        m.alive = true;
        g.mobs.push(m);
    }
    total
}

fn showcase_enemy(kind: EKind, x: f32, z: f32, yaw: f32, anim: f32, windup: f32) -> Enemy {
    let y = aetheria::world::floor_at(x, z) + 0.02;
    let sc = match kind {
        EKind::Brute => 1.42,
        EKind::Shaman => 0.92,
        _ => 1.0,
    };
    Enemy {
        key: (-1, -1),
        kind,
        pos: V3::new(x, y, z),
        home: V2::new(x, z),
        yaw,
        hp: 60.0,
        max_hp: 60.0,
        lvl: 1,
        radius: 0.5 * sc,
        height: 1.8 * sc,
        speed: 3.0,
        dmg: 10.0,
        xp: 10,
        alive: true,
        respawn: 0.0,
        atk_cd: 0.0,
        windup,
        attack_range: 2.0,
        hurt_t: 0.0,
        stun_t: 0.0,
        slow_t: 0.0,
        anim,
        seed: 1,
        chasing: true,
        knock: V2::default(),
        wander_t: 0.0,
        wander_ang: 0.0,
        wander_move: false,
    }
}

fn setup_showcase(g: &mut Game, mode: &str, px: f32, pz: f32) {
    let pi = std::f32::consts::PI;
    g.player.pos = V3::new(px, aetheria::world::floor_at(px, pz) + 0.05, pz);
    for _ in 0..4 {
        g.update(0.016);
    }
    g.enemies.clear();
    g.mobs.clear();
    g.loot.clear();
    g.projectiles.clear();
    let mut target = V3::new(px, g.player.pos.y + 1.1, pz);
    let mut dist = 5.2f32;
    let mut pitch = 0.06f32;
    let mut yaw = 0.0f32;
    let gy = |x: f32, z: f32| aetheria::world::floor_at(x, z);
    match mode {
        "models" => {
            g.player.yaw = pi;
            g.player.anim_t = 0.17;
            g.player.attack = Some(Attack { kind: 1, t: 0.15, dur: 0.38, hit_t: 0.0, hit_done: false });
            g.player.vel = V3::ZERO;
            g.player.on_ground = true;
            g.enemies.push(showcase_enemy(EKind::Shaman, px - 4.15, pz + 0.35, pi, 1.3, 0.0));
            g.enemies.push(showcase_enemy(EKind::Brute, px - 2.55, pz + 0.05, pi, 0.4, 0.0));
            g.enemies.push(showcase_enemy(EKind::Raider, px + 1.55, pz + 0.15, pi, 0.2, 0.0));
            g.enemies.push(showcase_enemy(EKind::Wisp, px + 2.75, pz + 0.55, pi, 0.6, 0.0));
            g.enemies.last_mut().unwrap().pos.y = gy(px + 2.75, pz + 0.55) + 1.25;
            let ex = px + 4.15;
            let ez = pz + 0.95;
            g.elder = V2::new(ex, ez);
            target = V3::new(px - 0.10, gy(px, pz) + 1.05, pz + 0.2);
            dist = 6.4;
            pitch = 0.05;
            yaw = 0.0;
        }
        "models_back" => {
            g.player.yaw = pi;
            g.player.anim_t = 0.19;
            g.player.vel = V3::new(0.0, 0.0, -4.5);
            g.player.on_ground = true;
            g.enemies.push(showcase_enemy(EKind::Raider, px + 1.15, pz - 2.5, -pi * 0.78, 0.2, 0.0));
            g.enemies.push(showcase_enemy(EKind::Brute, px + 2.55, pz - 3.3, -pi * 0.70, 0.6, 0.0));
            let ex = px - 2.1;
            let ez = pz - 1.8;
            g.elder = V2::new(ex, ez);
            target = V3::new(px + 0.45, gy(px, pz) + 1.20, pz - 1.1);
            dist = 4.6;
            pitch = 0.13;
            yaw = pi + 0.36;
        }
        "mobs" => {
            let list = [(0usize, 0.0f32), (1, 0.0), (2, 0.0), (3, 0.0), (5, 0.0), (6, 0.0), (18, 0.0)];
            g.player.pos = V3::new(px, gy(px, pz - 9.0) + 0.05, pz - 9.0);
            let w = showcase_row(g, px, pz, &list, 0.45);
            let _ = w;
            target = V3::new(px, gy(px, pz) + 0.95, pz + 0.25);
            dist = 7.8;
            pitch = 0.15;
            yaw = 0.0;
        }
        "mobs2" => {
            let list = [(7usize, 0.0f32), (8, 0.0), (9, 0.0), (10, 0.0), (11, 0.0), (12, 0.0), (13, 0.0), (14, 0.0), (15, 0.0), (16, 0.0), (17, 0.0)];
            g.player.pos = V3::new(px, gy(px, pz - 9.0) + 0.05, pz - 9.0);
            showcase_row(g, px, pz, &list, 0.40);
            target = V3::new(px, gy(px, pz) + 0.52, pz + 0.22);
            dist = 6.6;
            pitch = 0.16;
            yaw = 0.0;
        }
        "mobs3" => {
            let list = [(20usize, 0.72f32), (21, 0.85), (22, 0.85), (23, 0.82), (24, 0.82), (25, 0.82), (27, 0.62), (26, 0.62)];
            g.player.pos = V3::new(px, gy(px, pz - 9.0) + 0.05, pz - 9.0);
            showcase_row(g, px, pz, &list, 0.35);
            target = V3::new(px, gy(px, pz) + 0.72, pz + 0.2);
            dist = 5.2;
            pitch = 0.14;
            yaw = 0.0;
        }
        "mobs4" => {
            let list = [(28usize, 0.9f32), (30, 1.1), (32, 1.2), (33, 1.0), (36, 0.55), (37, 0.55), (38, 0.55), (31, 1.45)];
            g.player.pos = V3::new(px, gy(px, pz - 10.0) + 0.05, pz - 10.0);
            showcase_row(g, px, pz, &list, 0.45);
            target = V3::new(px, gy(px, pz) + 1.0, pz + 0.2);
            dist = 7.0;
            pitch = 0.15;
            yaw = 0.0;
        }
        "mobs5" => {
            let list = [(35usize, 0.55f32), (39, 0.6), (40, 0.6), (41, 0.6), (43, 0.8), (42, 1.1)];
            g.player.pos = V3::new(px, gy(px, pz - 10.0) + 0.05, pz - 10.0);
            showcase_row(g, px, pz, &list, 0.45);
            target = V3::new(px, gy(px, pz) + 0.75, pz + 0.2);
            dist = 6.6;
            pitch = 0.15;
            yaw = 0.0;
        }
        "casts" => {
            // Row of the new ground cast visuals with a fire charge sigil on the caster.
            g.player.pos = V3::new(px, gy(px, pz) + 0.05, pz);
            g.player.yaw = 0.0;
            g.player.attack = Some(Attack { kind: 8, t: 0.12, dur: 1e9, hit_t: 1e9, hit_done: false });
            g.charge = Some((0usize, 0usize, 0.85));
            g.time = 3.0;
            {
                let mut add = |kind: u8, x: f32, z: f32, t: f32, life: f32, color: [f32; 4], m: f32| {
                    let wx = px + x;
                    let wz = pz + z;
                    g.magic_fx.push(MagicFx { kind, pos: V3::new(wx, gy(wx, wz) + 0.06, wz), t, life, color, m });
                };
                add(4, -8.8, 4.5, 0.34, 1.0, [0.85, 0.68, 0.42, 1.0], 4.2);  // stone spikes
                add(5, -2.9, 4.5, 0.34, 0.95, [0.70, 0.92, 1.0, 1.0], 4.2); // ice crystals
                add(7, 2.9, 4.5, 0.28, 0.80, [1.0, 0.52, 0.18, 1.0], 4.2);  // flame pillars
                add(8, 8.8, 4.5, 0.26, 0.80, [1.0, 0.78, 0.36, 1.0], 4.4);  // ground cracks
                add(6, 0.0, 12.5, 0.48, 1.25, [0.74, 0.62, 1.0, 1.0], 4.4); // cyclone
            }
            target = V3::new(px, gy(px, pz) + 1.8, pz + 5.5);
            dist = 19.0;
            pitch = 0.36;
            yaw = 0.0;
        }
        "casts2" => {
            // Sky rift, sky bolt, doom hole and the four cast bodies in flight.
            g.player.pos = V3::new(px, gy(px, pz) + 0.05, pz);
            g.player.yaw = 0.0;
            g.time = 3.0;
            {
                let mut add = |kind: u8, x: f32, z: f32, t: f32, life: f32, color: [f32; 4], m: f32| {
                    let wx = px + x;
                    let wz = pz + z;
                    g.magic_fx.push(MagicFx { kind, pos: V3::new(wx, gy(wx, wz) + 0.06, wz), t, life, color, m });
                };
                add(9, 0.0, 10.0, 1.1, 2.9, [1.0, 0.42, 0.16, 1.0], 2.8);    // fire sky rift
                add(3, -9.0, 8.0, 0.10, 0.50, [0.78, 0.66, 1.0, 1.0], 11.0); // sky bolt
                add(1, 9.5, 7.5, 0.35, 1.6, [0.35, 0.18, 0.62, 1.0], 1.7);   // doom hole
            }
            {
                let mut boom = |style: u8, x: f32, z: f32, t: f32, radius: f32, color: [f32; 4], big: f32| {
                    let wx = px + x;
                    let wz = pz + z;
                    g.booms.push(Boom { pos: V3::new(wx, gy(wx, wz) + 0.18, wz), t, radius, dmg: 0.0, knock: 0.0, slow: 0.0, color, big, style });
                };
                boom(1, -9.5, 6.0, 0.17, 3.0, [1.0, 0.45, 0.2, 1.0], 1.2);   // fireball
                boom(2, -3.2, 6.5, 0.21, 2.8, [0.45, 0.82, 1.0, 1.0], 1.0);  // ice orb
                boom(3, 3.2, 6.5, 0.13, 2.8, [0.70, 0.58, 1.0, 1.0], 1.2);   // thunder ball
                boom(4, 9.5, 6.0, 0.15, 3.2, [1.0, 0.78, 0.36, 1.0], 1.6);   // golden fist
            }
            target = V3::new(px, gy(px, pz) + 4.0, pz + 6.0);
            dist = 25.0;
            pitch = 0.34;
            yaw = 0.0;
        }
        "casts3" => {
            // Super set pieces: sky rift, sky bolt and Doom hole.
            g.player.pos = V3::new(px, gy(px, pz) + 0.05, pz);
            g.player.yaw = 0.0;
            g.time = 3.0;
            {
                let mut add = |kind: u8, x: f32, z: f32, t: f32, life: f32, color: [f32; 4], m: f32| {
                    let wx = px + x;
                    let wz = pz + z;
                    g.magic_fx.push(MagicFx { kind, pos: V3::new(wx, gy(wx, wz) + 0.06, wz), t, life, color, m });
                };
                add(9, 0.0, 9.0, 1.1, 2.9, [1.0, 0.42, 0.16, 1.0], 2.8);    // fire sky rift
                add(3, 9.0, 7.0, 0.10, 0.50, [0.78, 0.66, 1.0, 1.0], 11.0); // sky bolt
                add(1, -9.0, 7.0, 0.35, 1.6, [0.35, 0.18, 0.62, 1.0], 1.7); // doom hole
            }
            target = V3::new(px, gy(px, pz) + 5.0, pz + 7.0);
            dist = 30.0;
            pitch = 0.30;
            yaw = 0.0;
        }
        "poses" => {
            // Instant cast pose (attack kind 11).
            g.player.yaw = pi;
            g.player.attack = Some(Attack { kind: 11, t: 0.21, dur: 0.42, hit_t: 1e9, hit_done: true });
            target = V3::new(px, gy(px, pz) + 1.10, pz + 0.2);
            dist = 5.0;
            pitch = 0.05;
            yaw = 0.0;
        }
        "poses2" => {
            // Super cast pose (attack kind 10).
            g.player.yaw = pi;
            g.player.attack = Some(Attack { kind: 10, t: 0.75, dur: 1.5, hit_t: 1e9, hit_done: true });
            target = V3::new(px, gy(px, pz) + 1.15, pz + 0.2);
            dist = 5.2;
            pitch = 0.05;
            yaw = 0.0;
        }
        "poses3" => {
            // Titan Charge rush pose.
            g.player.yaw = pi;
            g.player.rush_t = 0.5;
            g.player.anim_t = 0.07;
            g.player.vel = V3::new(0.0, 0.0, -12.0);
            target = V3::new(px, gy(px, pz) + 1.05, pz + 1.0);
            dist = 6.4;
            pitch = 0.08;
            yaw = 0.35;
        }
        _ => {}
    }
    let aspect = g.w / g.h.max(1.0);
    let dir = V3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
    let mut eye = target - dir * dist;
    let min_y = gy(eye.x, eye.z).max(0.3) + 0.9;
    if eye.y < min_y {
        eye.y = min_y;
    }
    g.cam_yaw = yaw;
    g.cam_pitch = pitch;
    g.cam_pos = eye;
    g.cam_target = target;
    g.view = Mat4::look_at(eye, target, V3::UP);
    g.proj = Mat4::perspective(62f32.to_radians(), aspect, 0.12, 2600.0);
    g.view_proj = g.proj.mul(&g.view);
}
