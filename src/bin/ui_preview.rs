//! CPU rasterizer for the 2D HUD batch. It draws the same triangles as the
//! OpenGL ES path, so UI layout and text can be reviewed on a desktop.

use aetheria::game::Game;
use aetheria::math::V3;
use aetheria::ui::{self, UiBatch};
use std::io::Write;

struct Canvas {
    w: usize,
    h: usize,
    ss: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, ss: 2, px: vec![[0.0, 0.0, 0.0, 1.0]; w * h * 4] }
    }
    fn set_bg(&mut self, x: usize, y: usize, c: [f32; 3]) {
        let w = self.w * self.ss;
        for yy in 0..self.ss {
            for xx in 0..self.ss {
                self.px[(y * self.ss + yy) * w + x * self.ss + xx] = [c[0], c[1], c[2], 1.0];
            }
        }
    }
    fn blend(&mut self, x: usize, y: usize, c: [f32; 4]) {
        let w = self.w * self.ss;
        let d = &mut self.px[y * w + x];
        let a = c[3].clamp(0.0, 1.0);
        d[0] = c[0] * a + d[0] * (1.0 - a);
        d[1] = c[1] * a + d[1] * (1.0 - a);
        d[2] = c[2] * a + d[2] * (1.0 - a);
        d[3] = 1.0;
    }
    fn tri(&mut self, a: (f32, f32, f32, f32, [f32; 4]), b: (f32, f32, f32, f32, [f32; 4]), c: (f32, f32, f32, f32, [f32; 4])) {
        let ss = self.ss as f32;
        let (x0, y0) = (a.0 * ss, a.1 * ss);
        let (x1, y1) = (b.0 * ss, b.1 * ss);
        let (x2, y2) = (c.0 * ss, c.1 * ss);
        let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
        if den.abs() < 1e-7 {
            return;
        }
        // Untextured shapes all sample the white atlas texel; skip the lookup for them.
        let flat = a.2 == b.2 && b.2 == c.2 && a.3 == b.3 && b.3 == c.3;
        let minx = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let maxx = (x0.max(x1).max(x2).ceil() as usize).min(self.w * self.ss);
        let miny = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let maxy = (y0.max(y1).max(y2).ceil() as usize).min(self.h * self.ss);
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
                        a.4[0] * w0 + b.4[0] * w1 + c.4[0] * w2,
                        a.4[1] * w0 + b.4[1] * w1 + c.4[1] * w2,
                        a.4[2] * w0 + b.4[2] * w1 + c.4[2] * w2,
                        a.4[3] * w0 + b.4[3] * w1 + c.4[3] * w2,
                    ];
                    if !flat {
                        let u = a.2 * w0 + b.2 * w1 + c.2 * w2;
                        let v = a.3 * w0 + b.3 * w1 + c.3 * w2;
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
    fn draw_batch(&mut self, verts: &[ui::UiVertex]) {
        for t in verts.chunks_exact(3) {
            self.tri(
                (t[0].x, t[0].y, t[0].u, t[0].v, t[0].color),
                (t[1].x, t[1].y, t[1].u, t[1].v, t[1].color),
                (t[2].x, t[2].y, t[2].u, t[2].v, t[2].color),
            );
        }
    }
    fn write_ppm(&self, path: &str) {
        let mut out = Vec::with_capacity(self.w * self.h * 3 + 32);
        out.extend_from_slice(format!("P6\n{} {}\n255\n", self.w, self.h).as_bytes());
        let sw = self.w * self.ss;
        for y in 0..self.h {
            for x in 0..self.w {
                let mut acc = [0.0f32; 3];
                for yy in 0..self.ss {
                    for xx in 0..self.ss {
                        let p = self.px[(y * self.ss + yy) * sw + x * self.ss + xx];
                        acc[0] += p[0];
                        acc[1] += p[1];
                        acc[2] += p[2];
                    }
                }
                let n = (self.ss * self.ss) as f32;
                for c in acc {
                    out.push(((c / n).clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                }
            }
        }
        std::fs::File::create(path).unwrap().write_all(&out).unwrap();
    }
}

fn talk_to_elder(g: &mut Game) {
    let y = aetheria::world::floor_at(g.elder.x + 1.0, g.elder.y) + 0.05;
    g.player.pos = V3::new(g.elder.x + 1.0, y, g.elder.y);
    g.update(0.016);
    let hit = ui::interact_hit(g.w, g.h);
    g.pointer_down(9, hit.cx(), hit.cy());
    g.update(0.016);
    g.pointer_up(9);
    g.update(0.016);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let state = args.get(1).map(|s| s.as_str()).unwrap_or("title");
    let out = args.get(2).map(|s| s.as_str()).unwrap_or("dist/preview.ppm");
    let w: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(900.0);
    let h: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(420.0);
    let mut g = Game::new(None);
    g.resize(w, h);

    let mut sky = UiBatch::new();
    let mut ui_batch = UiBatch::new();
    match state {
        "title" | "title_save" | "title_prerender" => {
            if state == "title_save" || state == "title_prerender" {
                g.has_save = true;
            }
            g.update(0.06);
            if state == "title_prerender" {
                g.update(0.06);
                if let Some(hit) = ui::title_buttons(g.w, g.h, g.has_save).into_iter().find(|h| h.btn == ui::Btn::Create) {
                    g.pointer_down(1, hit.cx(), hit.cy());
                    g.pointer_up(1);
                }
                for _ in 0..180 {
                    g.update(1.0 / 60.0);
                }
            }
        }
        _ => {
            g.set_title_seed(3);
            g.start_new_world();
            g.player.lvl = 4;
            g.player.xp = 220;
            g.player.gold = 128;
            g.player.pots = 3;
            g.player.kills = 7;
            g.player.hp = aetheria::game::hp_max(4) * 0.72;
            g.player.mp = aetheria::game::mp_max(4) * 0.55;
            g.quest = 1;
            g.quest_kills = 4;
            g.time_of_day = 0.63;
            g.update(0.016);
            g.toasts.clear();
            g.toasts.push(("GLOOMTUSKS DEFEATED: 4/5".to_string(), 2.4));
            g.banner_t = 0.0;
            match state {
                "game" => {}
                "dialogue" => talk_to_elder(&mut g),
                "reward" => {
                    g.quest = 2;
                    g.quest_kills = aetheria::game::QUEST_GOAL;
                    g.update(0.016);
                    g.toasts.clear();
                    talk_to_elder(&mut g);
                }
                "pause" => {
                    g.on_back();
                }
                "gfx" => {
                    g.on_back();
                    g.gfx_open = true;
                }
                "hud_gfx" => {
                    g.gfx_open = true;
                }
                other => panic!("unknown state {other}"),
            }
        }
    }

    let mut cv = Canvas::new(w as usize, h as usize);
    // Background: night-to-dusk gradient that stands in for the 3D world.
    for y in 0..h as usize {
        let t = y as f32 / h.max(1.0);
        let c = [0.07 + t * 0.05, 0.10 + t * 0.06, 0.13 + t * 0.04];
        for x in 0..w as usize {
            cv.set_bg(x, y, c);
        }
    }
    if state.starts_with("title") {
        g.build_sky(&mut sky);
        cv.draw_batch(&sky.v);
    }
    g.build_ui(&mut ui_batch);
    cv.draw_batch(&ui_batch.v);
    cv.write_ppm(out);
    println!("wrote {out}: {} UI triangles, {} px", ui_batch.v.len() / 3, w * h);
}
