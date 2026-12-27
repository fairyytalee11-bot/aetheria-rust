//! CPU preview of a 3D gameplay frame (world + sky + HUD). Desktop check only.

use aetheria::game::Game;
use aetheria::math::V3;
use aetheria::ui::{self, UiBatch};
use std::io::Write;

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
        let hit = ui::game_buttons(g.w, g.h).into_iter().find(|h| h.btn == ui::Btn::Attack).unwrap();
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
    let fm = g.fog_mul();
    let (fog0, fog1) = (150.0 * fm, 460.0 * fm);
    let project = |p: V3| -> Option<(f32, f32, f32)> {
        let c = vp.transform(p);
        if c[3] <= 0.01 {
            return None;
        }
        let x = (c[0] / c[3] * 0.5 + 0.5) * w as f32;
        let y = (1.0 - (c[1] / c[3] * 0.5 + 0.5)) * h as f32;
        Some((x, y, c[3]))
    };
    let shade = |pos: V3, norm: V3, c: [f32; 4]| -> [f32; 4] {
        let mut col = [c[0], c[1], c[2]];
        let nl = (norm.x * norm.x + norm.y * norm.y + norm.z * norm.z).sqrt();
        if nl > 0.05 {
            let n = V3::new(norm.x / nl, norm.y / nl, norm.z / nl);
            let d = (n.x * pal.sun_dir.x + n.y * pal.sun_dir.y + n.z * pal.sun_dir.z).max(0.0);
            let wr = ((n.x * pal.sun_dir.x + n.y * pal.sun_dir.y + n.z * pal.sun_dir.z) * 0.6 + 0.4).max(0.0);
            let sky = 0.5 + 0.5 * n.y;
            let am = 0.70 + 0.30 * sky;
            for k in 0..3 {
                let amb = pal.ambient[k] * am;
                let bounce = [0.10, 0.07, 0.03][k] * (1.0 - sky) * pal.sun_color[k];
                let lit = col[k] * (amb + pal.sun_color[k] * (d * 0.62 + wr * 0.24) + bounce);
                col[k] = lit.max(c[k] * 0.34);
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
        let dist = ((pos.x - cam.x).powi(2) + (pos.y - cam.y).powi(2) + (pos.z - cam.z).powi(2)).sqrt();
        let mut f = ((dist - fog0) / (fog1 - fog0)).clamp(0.0, 1.0);
        f = f * f * (3.0 - 2.0 * f);
        for k in 0..3 {
            col[k] = col[k] * (1.0 - f) + pal.fog[k] * f;
        }
        [col[0], col[1], col[2], c[3]]
    };
    let draw_mesh = |cv: &mut Canvas, verts: &[aetheria::mesh::WorldVertex], depth: bool| {
        for t in verts.chunks_exact(3) {
            let mut pts = [(0.0f32, 0.0f32, 0.0f32, [0.0f32; 4]); 3];
            let mut ok = true;
            for k in 0..3 {
                let v = t[k];
                match project(V3::new(v.pos[0], v.pos[1], v.pos[2])) {
                    Some((x, y, z)) => {
                        pts[k] = (x, y, z, shade(V3::new(v.pos[0], v.pos[1], v.pos[2]), V3::new(v.norm[0], v.norm[1], v.norm[2]), v.color));
                    }
                    None => {
                        ok = false;
                    }
                }
            }
            if ok {
                cv.fill_tri(pts, depth);
            }
        }
    };
    let draw_mesh_alpha = |cv: &mut Canvas, verts: &[aetheria::mesh::WorldVertex]| {
        for t in verts.chunks_exact(3) {
            let mut pts = [(0.0f32, 0.0f32, 0.0f32, [0.0f32; 4]); 3];
            let mut ok = true;
            for k in 0..3 {
                let v = t[k];
                match project(V3::new(v.pos[0], v.pos[1], v.pos[2])) {
                    Some((x, y, z)) => {
                        pts[k] = (x, y, z, shade(V3::new(v.pos[0], v.pos[1], v.pos[2]), V3::new(v.norm[0], v.norm[1], v.norm[2]), v.color));
                    }
                    None => {
                        ok = false;
                    }
                }
            }
            if ok {
                // depth-tested but no depth write, like the GL blend pass
                let old = cv.zbuf.clone();
                cv.fill_tri(pts, true);
                cv.zbuf = old;
            }
        }
    };
    // Additive pass: raw colour (no lighting or fog), depth-tested without depth write.
    let draw_mesh_add = |cv: &mut Canvas, verts: &[aetheria::mesh::WorldVertex]| {
        for t in verts.chunks_exact(3) {
            let mut pts = [(0.0f32, 0.0f32, 0.0f32, [0.0f32; 4]); 3];
            let mut ok = true;
            for k in 0..3 {
                let v = t[k];
                match project(V3::new(v.pos[0], v.pos[1], v.pos[2])) {
                    Some((x, y, z)) => pts[k] = (x, y, z, v.color),
                    None => ok = false,
                }
            }
            if ok {
                cv.fill_tri_mode(pts, true, true);
            }
        }
    };
    draw_mesh(&mut cv, &opaque, true);
    draw_mesh_alpha(&mut cv, &alpha);
    draw_mesh_add(&mut cv, &glow);

    // HUD over the world
    let mut hud = UiBatch::new();
    g.build_ui(&mut hud);
    cv.draw_ui(&hud.v[..]);
    let _ = sky_len;
    let _ = alpha.len();
    cv.write_ppm(out);
    println!("wrote {} ({} opaque, {} alpha, {} glow verts)", out, opaque.len(), alpha.len(), glow.len());
}
