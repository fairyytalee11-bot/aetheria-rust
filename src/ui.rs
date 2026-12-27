//! Immediate-mode HUD geometry. Everything is triangles, so the renderer needs
//! only one tiny untextured shader for all UI, text, icons and the sky.

use crate::font;
use crate::math::{clamp, rgba};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct UiVertex {
    pub x: f32,
    pub y: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Btn {
    Continue,
    SeedPrev,
    SeedNext,
    SeedRandom,
    WorldSize,
    Isles,
    QualityLow,
    QualityMed,
    QualityHigh,
    PrePrev,
    PreNext,
    Create,
    Pause,
    Resume,
    Save,
    Quit,
    Time,
    Sound,
    Attack,
    Jump,
    Dodge,
    Skill,
    SkillCycle,
    Fly,
    Sprint,
    Element,
    Potion,
    Interact,
    View,
    DialogueA,
    DialogueB,
    DialogueClose,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub btn: Btn,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Hit {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn r(&self) -> f32 {
        self.w.min(self.h) * 0.5
    }
}

pub fn ui_scale(w: f32, h: f32) -> f32 {
    (h / 390.0).min(w / 760.0).clamp(0.72, 2.6)
}

/// Joystick: HTML #joy is 132 px wide, 26 px from the left and 30 px from the bottom.
pub fn joy_center(w: f32, h: f32, s: f32) -> (f32, f32) {
    let _ = w;
    (92.0 * s, h - 96.0 * s)
}
pub fn joy_radius(s: f32) -> f32 {
    66.0 * s
}

/// Top-left stats panel: (x, y, w, h). Same split as HTML #stats.
pub fn stats_rect(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(w, h);
    let _ = h;
    (10.0 * s, 10.0 * s, 244.0 * s, 98.0 * s)
}

/// Potion chip in the bottom row of the stats panel.
pub fn potion_hit(w: f32, h: f32) -> Hit {
    let s = ui_scale(w, h);
    let (_, sy, _, _) = stats_rect(w, h);
    Hit {
        btn: Btn::Potion,
        x: 129.0 * s,
        y: sy + 75.0 * s,
        w: 58.0 * s,
        h: 19.0 * s,
    }
}

/// Left pill stack (HTML #acts2): FLY, SPRINT, VIEW. It sits above the joystick and
/// never overlaps the stats panel on short screens.
pub fn pill_hit(w: f32, h: f32, btn: Btn, idx: usize) -> Hit {
    let s = ui_scale(w, h);
    let (_, sy, _, sh) = stats_rect(w, h);
    let top = (h - 286.0 * s).max(sy + sh + 8.0 * s);
    Hit {
        btn,
        x: 10.0 * s,
        y: top + idx as f32 * 40.0 * s,
        w: 112.0 * s,
        h: 34.0 * s,
    }
}

/// View pill in the left pill stack (lowest pill).
pub fn view_hit(w: f32, h: f32) -> Hit {
    pill_hit(w, h, Btn::View, 2)
}

fn circle_hit(btn: Btn, cx: f32, cy: f32, r: f32) -> Hit {
    Hit {
        btn,
        x: cx - r,
        y: cy - r,
        w: r * 2.0,
        h: r * 2.0,
    }
}

/// All touch targets. Action orbs follow the HTML #acts offsets (r, b, s):
/// the centre sits r px from the right and b px from the bottom, the size is s px.
pub fn game_buttons(w: f32, h: f32) -> Vec<Hit> {
    let s = ui_scale(w, h);
    let top_y = 10.0 * s;
    let th = 33.0 * s;
    let gap = 6.0 * s;
    let pause_w = 78.0 * s;
    let snd_w = 78.0 * s;
    let time_w = 64.0 * s;
    let pause_x = w - 10.0 * s - pause_w;
    let snd_x = pause_x - gap - snd_w;
    let time_x = snd_x - gap - time_w;
    vec![
        circle_hit(Btn::Attack, w - 46.0 * s, h - 40.0 * s, 42.0 * s),
        circle_hit(Btn::Jump, w - 128.0 * s, h - 38.0 * s, 29.0 * s),
        circle_hit(Btn::Dodge, w - 196.0 * s, h - 38.0 * s, 26.0 * s),
        circle_hit(Btn::Skill, w - 44.0 * s, h - 136.0 * s, 35.0 * s),
        circle_hit(Btn::SkillCycle, w - 110.0 * s, h - 182.0 * s, 25.0 * s),
        circle_hit(Btn::Element, w - 46.0 * s, h - 218.0 * s, 25.0 * s),
        pill_hit(w, h, Btn::Fly, 0),
        pill_hit(w, h, Btn::Sprint, 1),
        Hit { btn: Btn::Time, x: time_x, y: top_y, w: time_w, h: th },
        Hit { btn: Btn::Sound, x: snd_x, y: top_y, w: snd_w, h: th },
        Hit { btn: Btn::Pause, x: pause_x, y: top_y, w: pause_w, h: th },
    ]
}

/// Gold interaction prompt: HTML #prompt sits 150 px above the bottom edge.
pub fn interact_hit(w: f32, h: f32) -> Hit {
    let s = ui_scale(w, h);
    Hit {
        btn: Btn::Interact,
        x: w * 0.5 - 100.0 * s,
        y: h - 190.0 * s,
        w: 200.0 * s,
        h: 40.0 * s,
    }
}

pub fn title_buttons(w: f32, h: f32, has_save: bool) -> Vec<Hit> {
    let s = ui_scale(w, h);
    let pw = (440.0 * s).min(w - 24.0);
    let px = (w - pw) * 0.5;
    let mut y = (h * 0.30).max(124.0 * s);
    let mut v = Vec::new();
    if has_save {
        v.push(Hit { btn: Btn::Continue, x: px, y, w: pw, h: 36.0 * s });
        y += 40.0 * s;
    }
    let bw = 42.0 * s;
    v.push(Hit { btn: Btn::SeedPrev, x: px, y, w: bw, h: 36.0 * s });
    v.push(Hit { btn: Btn::SeedNext, x: px + pw - bw, y, w: bw, h: 36.0 * s });
    v.push(Hit { btn: Btn::SeedRandom, x: px + pw - bw - 6.0 * s - 84.0 * s, y, w: 84.0 * s, h: 36.0 * s });
    y += 40.0 * s;
    let half = (pw - 6.0 * s) * 0.5;
    v.push(Hit { btn: Btn::WorldSize, x: px, y, w: half, h: 32.0 * s });
    v.push(Hit { btn: Btn::Isles, x: px + half + 6.0 * s, y, w: half, h: 32.0 * s });
    y += 36.0 * s;
    // Graphics preset: LOW / MED / HIGH segments in one row (HTML #sQ).
    let gap = 4.0 * s;
    let seg = (pw - 2.0 * gap) / 3.0;
    for (i, btn) in [Btn::QualityLow, Btn::QualityMed, Btn::QualityHigh].into_iter().enumerate() {
        v.push(Hit { btn, x: px + i as f32 * (seg + gap), y, w: seg, h: 30.0 * s });
    }
    y += 34.0 * s;
    // Pre-render time: < value > (HTML #sPre, 5 to 90 s).
    let pb = 40.0 * s;
    v.push(Hit { btn: Btn::PrePrev, x: px, y, w: pb, h: 30.0 * s });
    v.push(Hit { btn: Btn::PreNext, x: px + pw - pb, y, w: pb, h: 30.0 * s });
    y += 34.0 * s;
    v.push(Hit { btn: Btn::Create, x: px, y, w: pw, h: 42.0 * s });
    v
}

pub fn pause_buttons(w: f32, h: f32) -> Vec<Hit> {
    let s = ui_scale(w, h);
    let pw = (370.0 * s).min(w - 28.0);
    let px = (w - pw) * 0.5;
    let mut y = (h * 0.17).max(64.0 * s);
    let gap = 8.0 * s;
    let mut v = Vec::new();
    v.push(Hit { btn: Btn::Resume, x: px, y, w: pw, h: 46.0 * s });
    y += 46.0 * s + gap;
    let half = (pw - gap) * 0.5;
    v.push(Hit { btn: Btn::Save, x: px, y, w: half, h: 40.0 * s });
    v.push(Hit { btn: Btn::Time, x: px + half + gap, y, w: half, h: 40.0 * s });
    y += 40.0 * s + gap;
    v.push(Hit { btn: Btn::Sound, x: px, y, w: pw, h: 40.0 * s });
    y += 40.0 * s + gap;
    v.push(Hit { btn: Btn::Quit, x: px, y, w: pw, h: 40.0 * s });
    v
}

#[derive(Clone, Copy, Debug)]
pub struct DialogueRects {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub a: Hit,
    pub b: Hit,
    pub close: Hit,
}

/// Dialogue card: HTML #card is min(560 px, 100vw - 20 px) wide, 20 px above the bottom.
pub fn dialogue_rects(w: f32, h: f32) -> DialogueRects {
    let s = ui_scale(w, h);
    let cw = (560.0 * s).min(w - 20.0 * s);
    let ch = 196.0 * s;
    let x = (w - cw) * 0.5;
    let y = h - ch - 20.0 * s;
    let gap = 6.0 * s;
    let bw = (cw - 24.0 * s - gap) * 0.5;
    let by = y + ch - 12.0 * s - 38.0 * s;
    DialogueRects {
        x,
        y,
        w: cw,
        h: ch,
        a: Hit { btn: Btn::DialogueA, x: x + 12.0 * s, y: by, w: bw, h: 38.0 * s },
        b: Hit { btn: Btn::DialogueB, x: x + 12.0 * s + bw + gap, y: by, w: bw, h: 38.0 * s },
        close: Hit { btn: Btn::DialogueClose, x: x + cw - 46.0 * s, y: y + 23.0 * s, w: 34.0 * s, h: 34.0 * s },
    }
}

pub fn minimap_rect(w: f32, h: f32) -> (f32, f32, f32) {
    let s = ui_scale(w, h);
    let size = 90.0 * s;
    (w - 12.0 * s - size, 58.0 * s, size)
}

pub struct UiBatch {
    pub v: Vec<UiVertex>,
}

impl UiBatch {
    pub fn new() -> Self {
        Self { v: Vec::with_capacity(24_000) }
    }
    pub fn clear(&mut self) {
        self.v.clear();
    }
    pub fn vert(&mut self, x: f32, y: f32, c: [f32; 4]) {
        self.v.push(UiVertex { x, y, color: c });
    }
    pub fn tri(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], col: [f32; 4]) {
        self.vert(a[0], a[1], col);
        self.vert(b[0], b[1], col);
        self.vert(c[0], c[1], col);
    }
    pub fn quad(&mut self, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], col: [f32; 4]) {
        self.tri(p0, p1, p2, col);
        self.tri(p0, p2, p3, col);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: [f32; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.quad([x, y], [x + w, y], [x + w, y + h], [x, y + h], col);
    }
    pub fn rect_outline(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, col: [f32; 4]) {
        self.rect(x, y, w, t, col);
        self.rect(x, y + h - t, w, t, col);
        self.rect(x, y, t, h, col);
        self.rect(x + w - t, y, t, h, col);
    }
    pub fn gradient_rect(&mut self, x: f32, y: f32, w: f32, h: f32, top: [f32; 4], bottom: [f32; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.vert(x, y, top);
        self.vert(x + w, y, top);
        self.vert(x + w, y + h, bottom);
        self.vert(x, y, top);
        self.vert(x + w, y + h, bottom);
        self.vert(x, y + h, bottom);
    }
    /// Filled circle with an off-centre radial gradient (HTML `radial-gradient(circle at 35% 30%, inner, outer)`).
    pub fn circle_radial(&mut self, cx: f32, cy: f32, r: f32, inner: [f32; 4], outer: [f32; 4], segs: usize) {
        if r <= 0.0 {
            return;
        }
        self.circle(cx, cy, r, outer, segs);
        let fx = cx - r * 0.30;
        let fy = cy - r * 0.42;
        let n = segs.max(3);
        let mut prev = [cx + r, cy];
        for i in 1..=n {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            let p = [cx + a.cos() * r, cy + a.sin() * r];
            self.tri_fx(fx, fy, inner, prev[0], prev[1], outer, p[0], p[1], outer);
            prev = p;
        }
    }
    fn tri_fx(&mut self, ax: f32, ay: f32, ac: [f32; 4], bx: f32, by: f32, bc: [f32; 4], cx: f32, cy: f32, cc: [f32; 4]) {
        self.vert(ax, ay, ac);
        self.vert(bx, by, bc);
        self.vert(cx, cy, cc);
    }
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, col: [f32; 4], segs: usize) {
        if r <= 0.0 {
            return;
        }
        let n = segs.max(3);
        for i in 0..n {
            let a0 = std::f32::consts::TAU * i as f32 / n as f32;
            let a1 = std::f32::consts::TAU * (i + 1) as f32 / n as f32;
            self.tri(
                [cx, cy],
                [cx + a0.cos() * r, cy + a0.sin() * r],
                [cx + a1.cos() * r, cy + a1.sin() * r],
                col,
            );
        }
    }
    /// Filled ellipse (a scaled circle), used for soft clouds and glows.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: [f32; 4], segs: usize) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let n = segs.max(3);
        for i in 0..n {
            let a0 = std::f32::consts::TAU * i as f32 / n as f32;
            let a1 = std::f32::consts::TAU * (i + 1) as f32 / n as f32;
            self.tri(
                [cx, cy],
                [cx + a0.cos() * rx, cy + a0.sin() * ry],
                [cx + a1.cos() * rx, cy + a1.sin() * ry],
                col,
            );
        }
    }
    pub fn ring(&mut self, cx: f32, cy: f32, r_out: f32, r_in: f32, col: [f32; 4], segs: usize) {
        let n = segs.max(3);
        for i in 0..n {
            let a0 = std::f32::consts::TAU * i as f32 / n as f32;
            let a1 = std::f32::consts::TAU * (i + 1) as f32 / n as f32;
            let p0 = [cx + a0.cos() * r_in, cy + a0.sin() * r_in];
            let p1 = [cx + a0.cos() * r_out, cy + a0.sin() * r_out];
            let p2 = [cx + a1.cos() * r_out, cy + a1.sin() * r_out];
            let p3 = [cx + a1.cos() * r_in, cy + a1.sin() * r_in];
            self.quad(p0, p1, p2, p3, col);
        }
    }
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, width: f32, col: [f32; 4], segs: usize) {
        let n = segs.max(2);
        let mut px = cx + a0.cos() * r;
        let mut py = cy + a0.sin() * r;
        for i in 1..=n {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            let nx = cx + a.cos() * r;
            let ny = cy + a.sin() * r;
            self.line(px, py, nx, ny, width, col);
            px = nx;
            py = ny;
        }
    }
    pub fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: [f32; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        if r < 0.5 {
            self.rect(x, y, w, h, col);
            return;
        }
        // center + edge strips
        self.rect(x + r, y, w - 2.0 * r, h, col);
        self.rect(x, y + r, r, h - 2.0 * r, col);
        self.rect(x + w - r, y + r, r, h - 2.0 * r, col);
        // corners
        let centers = [
            (x + r, y + r, std::f32::consts::PI, 1.5 * std::f32::consts::PI),
            (x + w - r, y + r, 1.5 * std::f32::consts::PI, std::f32::consts::TAU),
            (x + w - r, y + h - r, 0.0, 0.5 * std::f32::consts::PI),
            (x + r, y + h - r, 0.5 * std::f32::consts::PI, std::f32::consts::PI),
        ];
        let steps = 4;
        for (cx, cy, a0, a1) in centers {
            for i in 0..steps {
                let t0 = a0 + (a1 - a0) * i as f32 / steps as f32;
                let t1 = a0 + (a1 - a0) * (i + 1) as f32 / steps as f32;
                self.tri(
                    [cx, cy],
                    [cx + t0.cos() * r, cy + t0.sin() * r],
                    [cx + t1.cos() * r, cy + t1.sin() * r],
                    col,
                );
            }
        }
    }
    /// Glass panel: 1 px cream border, dark warm glass fill, soft shadow and top highlight (HTML `.glass`).
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let border = rgba(0xFFECBE, 0.34);
        let bg = rgba(0x1E1610, 0.68);
        self.rounded_rect(x + 1.0, y + 2.5, w, h, r, rgba(0x000000, 0.32));
        self.rounded_rect(x, y, w, h, r, border);
        self.rounded_rect(x + 1.2, y + 1.2, w - 2.4, h - 2.4, (r - 1.2).max(0.0), bg);
        self.rounded_rect(x + 1.2, y + 1.2, w - 2.4, (h - 2.4) * 0.42, (r - 1.2).max(0.0), rgba(0xFFFFFF, 0.07));
    }
    /// Gold primary button: HTML linear-gradient(145deg, #ffe09a, #d79b34).
    pub fn gold_button(&mut self, hit: &Hit, r: f32) {
        self.rounded_rect(hit.x, hit.y + 1.5, hit.w, hit.h, r, rgba(0x000000, 0.35));
        self.rounded_rect(hit.x, hit.y, hit.w, hit.h, r, rgba(0xD79B34, 1.0));
        self.rounded_rect(hit.x + 1.2, hit.y + 1.2, hit.w - 2.4, hit.h * 0.55, (r - 1.2).max(0.0), rgba(0xFFE09A, 0.94));
        self.rounded_rect(hit.x + 1.2, hit.y + 1.2, hit.w - 2.4, hit.h * 0.24, (r - 1.2).max(0.0), rgba(0xFFF6D8, 0.34));
    }
    /// Glass button `.gb`: thin cream border, dark glass fill, light top edge. Active = gold gradient.
    pub fn glass_button(&mut self, hit: &Hit, r: f32, active: bool) {
        self.rounded_rect(hit.x, hit.y + 1.5, hit.w, hit.h, r, rgba(0x000000, 0.30));
        if active {
            self.rounded_rect(hit.x, hit.y, hit.w, hit.h, r, rgba(0xD79B34, 0.96));
            self.rounded_rect(hit.x + 1.2, hit.y + 1.2, hit.w - 2.4, hit.h * 0.55, (r - 1.2).max(0.0), rgba(0xFFE09A, 0.90));
            self.rounded_rect(hit.x + 1.2, hit.y + 1.2, hit.w - 2.4, hit.h * 0.24, (r - 1.2).max(0.0), rgba(0xFFF6D8, 0.30));
        } else {
            self.rounded_rect(hit.x, hit.y, hit.w, hit.h, r, rgba(0xFFECBE, 0.32));
            self.rounded_rect(hit.x + 1.2, hit.y + 1.2, hit.w - 2.4, hit.h - 2.4, (r - 1.2).max(0.0), rgba(0x1E1610, 0.74));
            self.rounded_rect(hit.x + 1.2, hit.y + 1.2, hit.w - 2.4, hit.h * 0.40, (r - 1.2).max(0.0), rgba(0xFFFFFF, 0.08));
        }
    }
    /// Rounded pill button (HTML `.pill`) with the same glass look as a `.gb` button.
    pub fn pill(&mut self, hit: &Hit, active: bool) {
        let r = hit.h * 0.42;
        self.glass_button(hit, r, active);
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, col: [f32; 4]) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.0001 {
            self.circle(x0, y0, w * 0.5, col, 6);
            return;
        }
        let nx = -dy / len * w * 0.5;
        let ny = dx / len * w * 0.5;
        self.quad(
            [x0 + nx, y0 + ny],
            [x1 + nx, y1 + ny],
            [x1 - nx, y1 - ny],
            [x0 - nx, y0 - ny],
            col,
        );
        self.circle(x0, y0, w * 0.5, col, 5);
        self.circle(x1, y1, w * 0.5, col, 5);
    }
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c0: [f32; 4], c1: [f32; 4]) {
        let r = h * 0.5;
        self.rounded_rect(x, y, w, h, r, rgba(0x000000, 0.48));
        let fw = (w - 2.0) * clamp(t, 0.0, 1.0);
        if fw > 0.6 {
            self.rounded_rect(x + 1.0, y + 1.0, fw, h - 2.0, (r - 1.0).max(0.0), c0);
            if fw > 4.0 {
                self.rounded_rect(x + 1.5, y + 1.5, (fw - 1.0).max(0.0), (h - 2.0) * 0.42, (r - 1.0).max(0.0), rgba(0xFFFFFF, 0.28));
            }
            let _ = c1;
        }
    }
    pub fn diamond(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: [f32; 4]) {
        self.quad([cx, cy - ry], [cx + rx, cy], [cx, cy + ry], [cx - rx, cy], col);
    }
    pub fn text(&mut self, x: f32, y: f32, size: f32, col: [f32; 4], text: &str) {
        self.text_ex(x, y, size, col, text, false);
    }
    pub fn text_bold(&mut self, x: f32, y: f32, size: f32, col: [f32; 4], text: &str) {
        self.text_ex(x, y, size, col, text, true);
    }
    fn text_ex(&mut self, x: f32, y: f32, size: f32, col: [f32; 4], text: &str, bold: bool) {
        let weight = (size * if bold { 0.165 } else { 0.135 }).max(1.25);
        let mut cx = x;
        let mut segs = Vec::with_capacity(12);
        for ch in text.chars() {
            if ch == '\n' {
                continue;
            }
            let u = ch.to_ascii_uppercase();
            segs.clear();
            font::glyph(u, &mut segs);
            let wchar = (font::char_advance(u, size) - size * 0.10) * 0.96;
            if u != ' ' {
                for sg in &segs {
                    let x0 = cx + sg[0] * wchar;
                    let y0 = y + sg[1] * size;
                    let x1 = cx + sg[2] * wchar;
                    let y1 = y + sg[3] * size;
                    self.line(x0, y0, x1, y1, weight, col);
                }
            }
            cx += font::char_advance(ch, size) * if u == ' ' { 1.0 } else { 0.94 };
        }
    }
    pub fn text_shadow(&mut self, x: f32, y: f32, size: f32, col: [f32; 4], text: &str, bold: bool) {
        let sh = (size * 0.09).max(1.0);
        let sc = rgba(0x000000, 0.62 * col[3]);
        if bold {
            self.text_bold(x + sh, y + sh, size, sc, text);
            self.text_bold(x, y, size, col, text);
        } else {
            self.text(x + sh, y + sh, size, sc, text);
            self.text(x, y, size, col, text);
        }
    }
    pub fn text_centered(&mut self, cx: f32, y: f32, size: f32, col: [f32; 4], text: &str) {
        let w = text_width_ui(text, size);
        self.text(cx - w * 0.5, y, size, col, text);
    }
    pub fn text_centered_shadow(&mut self, cx: f32, y: f32, size: f32, col: [f32; 4], text: &str, bold: bool) {
        let w = text_width_ui(text, size);
        self.text_shadow(cx - w * 0.5, y, size, col, text, bold);
    }
    /// Word-wrapped text. Returns the y just below the last line.
    pub fn wrapped(&mut self, x: f32, y: f32, size: f32, col: [f32; 4], text: &str, max_w: f32, line_h: f32) -> f32 {
        let mut cy = y;
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split_whitespace() {
                let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if text_width_ui(&trial, size) > max_w && !line.is_empty() {
                    self.text(x, cy, size, col, &line);
                    cy += line_h;
                    line = word.to_string();
                } else {
                    line = trial;
                }
            }
            if !line.is_empty() {
                self.text(x, cy, size, col, &line);
                cy += line_h;
            }
        }
        cy
    }
}

pub fn text_width_ui(text: &str, size: f32) -> f32 {
    let mut w = 0.0;
    for ch in text.chars() {
        let u = ch.to_ascii_uppercase();
        if u == ' ' {
            w += font::char_advance(ch, size);
        } else {
            w += font::char_advance(ch, size) * 0.94;
        }
    }
    w
}
