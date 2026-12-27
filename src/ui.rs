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
    /// One button per skill of the current element (index into that element's skill list).
    SkillAt(u8),
    /// One button per element (index into game::ELEMENTS).
    ElemAt(u8),
    Fly,
    Sprint,
    Potion,
    Interact,
    View,
    /// Open / close the deep graphics panel and step its rows (see game::GFX_ROWS).
    GfxOpen,
    GfxClose,
    GfxMinus(u8),
    GfxPlus(u8),
    GfxPreset(u8),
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

/// Skill orb centres: an arc that fans up and left from the attack orb. `i` runs 0..5.
pub fn skill_orb(w: f32, h: f32, n: usize, i: usize) -> (f32, f32, f32) {
    let s = ui_scale(w, h);
    let n = n.max(1);
    let ax = w - 48.0 * s;
    let ay = h - 44.0 * s;
    let radius = 150.0 * s;
    // Angles in degrees, measured counter-clockwise from the right: 90 = straight up.
    let a0 = if n <= 4 { 94.0f32 } else { 89.0f32 };
    let a1 = 158.0f32;
    let t = if n <= 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
    let deg = a0 + (a1 - a0) * t;
    let rad = deg.to_radians();
    (ax + rad.cos() * radius, ay - rad.sin() * radius, 24.0 * s)
}

/// Element gem centres: a rune row centred along the bottom edge. `i` runs 0..5.
pub fn elem_gem(w: f32, h: f32, i: usize) -> (f32, f32, f32) {
    let s = ui_scale(w, h);
    let step = 44.0 * s;
    let total = 5.0 * step;
    let x0 = w * 0.5 - total * 0.5 + step * 0.5;
    (x0 + i as f32 * step, h - 28.0 * s, 18.0 * s)
}

/// All touch targets. Action orbs sit in the lower right corner; each skill of the current
/// element and each element gem has its own hit target.
pub fn game_buttons(w: f32, h: f32, n_skills: usize) -> Vec<Hit> {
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
    let mut v = vec![
        circle_hit(Btn::Attack, w - 48.0 * s, h - 44.0 * s, 46.0 * s),
        circle_hit(Btn::Jump, w - 130.0 * s, h - 40.0 * s, 30.0 * s),
        circle_hit(Btn::Dodge, w - 200.0 * s, h - 40.0 * s, 27.0 * s),
        pill_hit(w, h, Btn::Fly, 0),
        pill_hit(w, h, Btn::Sprint, 1),
        Hit { btn: Btn::Time, x: time_x, y: top_y, w: time_w, h: th },
        Hit { btn: Btn::Sound, x: snd_x, y: top_y, w: snd_w, h: th },
        Hit { btn: Btn::Pause, x: pause_x, y: top_y, w: pause_w, h: th },
    ];
    for i in 0..n_skills.min(5) {
        let (sx, sy, sr) = skill_orb(w, h, n_skills.min(5), i);
        v.push(circle_hit(Btn::SkillAt(i as u8), sx, sy, sr + 2.0 * s));
    }
    for i in 0..5usize {
        let (ex, ey, er) = elem_gem(w, h, i);
        v.push(circle_hit(Btn::ElemAt(i as u8), ex, ey, er + 1.0 * s));
    }
    v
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
    let mut y = (h * 0.28).max(112.0 * s);
    let mut v = Vec::new();
    if has_save {
        v.push(Hit { btn: Btn::Continue, x: px, y, w: pw, h: 34.0 * s });
        y += 38.0 * s;
    }
    let bw = 40.0 * s;
    v.push(Hit { btn: Btn::SeedPrev, x: px, y, w: bw, h: 34.0 * s });
    v.push(Hit { btn: Btn::SeedNext, x: px + pw - bw, y, w: bw, h: 34.0 * s });
    v.push(Hit { btn: Btn::SeedRandom, x: px + pw - bw - 6.0 * s - 84.0 * s, y, w: 84.0 * s, h: 34.0 * s });
    y += 38.0 * s;
    let half = (pw - 6.0 * s) * 0.5;
    v.push(Hit { btn: Btn::WorldSize, x: px, y, w: half, h: 30.0 * s });
    v.push(Hit { btn: Btn::Isles, x: px + half + 6.0 * s, y, w: half, h: 30.0 * s });
    y += 34.0 * s;
    // Graphics preset: LOW / MED / HIGH segments in one row (HTML #sQ).
    let gap = 4.0 * s;
    let seg = (pw - 2.0 * gap) / 3.0;
    for (i, btn) in [Btn::QualityLow, Btn::QualityMed, Btn::QualityHigh].into_iter().enumerate() {
        v.push(Hit { btn, x: px + i as f32 * (seg + gap), y, w: seg, h: 28.0 * s });
    }
    y += 32.0 * s;
    // Deep graphics panel (render / LOD / detail / grass distance, density and more).
    v.push(Hit { btn: Btn::GfxOpen, x: px, y, w: pw, h: 28.0 * s });
    y += 32.0 * s;
    // Pre-render time: < value > (HTML #sPre, 5 to 90 s).
    let pb = 40.0 * s;
    v.push(Hit { btn: Btn::PrePrev, x: px, y, w: pb, h: 28.0 * s });
    v.push(Hit { btn: Btn::PreNext, x: px + pw - pb, y, w: pb, h: 28.0 * s });
    y += 32.0 * s;
    v.push(Hit { btn: Btn::Create, x: px, y, w: pw, h: 40.0 * s });
    v
}

pub fn pause_buttons(w: f32, h: f32) -> Vec<Hit> {
    let s = ui_scale(w, h);
    let pw = (370.0 * s).min(w - 28.0);
    let px = (w - pw) * 0.5;
    let mut y = (h * 0.13).max(54.0 * s);
    let gap = 6.0 * s;
    let mut v = Vec::new();
    v.push(Hit { btn: Btn::Resume, x: px, y, w: pw, h: 40.0 * s });
    y += 40.0 * s + gap;
    let half = (pw - gap) * 0.5;
    v.push(Hit { btn: Btn::Save, x: px, y, w: half, h: 34.0 * s });
    v.push(Hit { btn: Btn::Time, x: px + half + gap, y, w: half, h: 34.0 * s });
    y += 34.0 * s + gap;
    v.push(Hit { btn: Btn::Sound, x: px, y, w: pw, h: 34.0 * s });
    y += 34.0 * s + gap;
    v.push(Hit { btn: Btn::GfxOpen, x: px, y, w: pw, h: 34.0 * s });
    y += 34.0 * s + gap;
    v.push(Hit { btn: Btn::Quit, x: px, y, w: pw, h: 34.0 * s });
    v
}

/// Deep graphics panel rectangle: (x, y, w, h). A tall card centred on the screen.
pub fn gfx_rect(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(w, h);
    let pw = (440.0 * s).min(w - 20.0);
    let ph = (height_for_rows() * s + 128.0 * s).min(h - 16.0 * s);
    ((w - pw) * 0.5, (h - ph) * 0.5, pw, ph)
}
fn height_for_rows() -> f32 {
    8.0 * 28.0 + 12.0
}

/// Touch targets of the deep graphics panel: presets in the header, a minus/plus pair for every
/// row and a DONE button at the bottom.
pub fn gfx_buttons(w: f32, h: f32) -> Vec<Hit> {
    let s = ui_scale(w, h);
    let (x, y, pw, ph) = gfx_rect(w, h);
    let mut v = Vec::new();
    // Preset row.
    let gap = 4.0 * s;
    let seg = (pw - 24.0 * s - 2.0 * gap) / 3.0;
    for (i, btn) in [Btn::GfxPreset(0), Btn::GfxPreset(1), Btn::GfxPreset(2)].into_iter().enumerate() {
        v.push(Hit { btn, x: x + 12.0 * s + i as f32 * (seg + gap), y: y + 38.0 * s, w: seg, h: 26.0 * s });
    }
    // Rows.
    let rows = crate::game::GFX_ROWS;
    let row_h = 28.0 * s;
    let mut ry = y + 74.0 * s;
    for r in 0..rows {
        let bw = 28.0 * s;
        let bh = 22.0 * s;
        v.push(Hit { btn: Btn::GfxMinus(r as u8), x: x + pw - 112.0 * s, y: ry + 2.0 * s, w: bw, h: bh });
        v.push(Hit { btn: Btn::GfxPlus(r as u8), x: x + pw - 40.0 * s, y: ry + 2.0 * s, w: bw, h: bh });
        ry += row_h;
    }
    v.push(Hit { btn: Btn::GfxClose, x: x + 12.0 * s, y: y + ph - 40.0 * s, w: pw - 24.0 * s, h: 30.0 * s });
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
    /// Fantasy panel: dark varnished wood, gold double border and four corner gems.
    pub fn fantasy_panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.rounded_rect(x + 1.5, y + 3.0, w, h, r, rgba(0x000000, 0.40));
        self.rounded_rect(x, y, w, h, r, rgba(0x3A2A10, 0.97));
        self.rounded_rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, (r - 1.0).max(0.0), rgba(0xE8C36A, 0.94));
        self.rounded_rect(x + 2.6, y + 2.6, w - 5.2, h - 5.2, (r - 2.6).max(0.0), rgba(0x1C1611, 0.88));
        self.rounded_rect(x + 2.6, y + 2.6, w - 5.2, h * 0.36, (r - 2.6).max(0.0), rgba(0x7A5628, 0.22));
        self.rounded_rect(x + 2.6, y + h * 0.72, w - 5.2, (h * 0.28 - 2.6).max(0.0), (r - 2.6).max(0.0), rgba(0x000000, 0.20));
        let k = (r * 0.24).clamp(2.0, 4.0);
        for (cx, cy) in [(x + 2.0, y + 2.0), (x + w - 2.0, y + 2.0), (x + 2.0, y + h - 2.0), (x + w - 2.0, y + h - 2.0)] {
            self.diamond(cx, cy, k * 1.6, k * 1.6, rgba(0x2A1D0C, 0.96));
            self.diamond(cx, cy, k, k, rgba(0xFFE8A8, 0.96));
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
    /// Glass panel: now a fantasy wood-and-gold card (same signature, new look).
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.fantasy_panel(x, y, w, h, r);
    }
    /// HTML gold material: `linear-gradient(145deg,#ffe09a,#d79b34)` plus a soft drop shadow.
    fn gold_fill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.rounded_rect(x, y + 5.0, w, h, r + 4.0, rgba(0x000000, 0.10));
        self.rounded_rect(x, y + 3.0, w, h, r + 1.0, rgba(0x000000, 0.18));
        self.rounded_rect(x, y, w, h, r, rgba(0xD79B34, 1.0));
        // Upper-left light of the 145deg gradient.
        self.rounded_rect(x, y, w, h * 0.55, r, rgba(0xFFE09A, 0.55));
        self.rounded_rect(x, y, w, h * 0.30, r, rgba(0xFFF2CC, 0.30));
    }
    /// Gold primary button: HTML `.ov .pri` / `.seg button.on` material.
    pub fn gold_button(&mut self, hit: &Hit, r: f32) {
        self.gold_fill(hit.x, hit.y, hit.w, hit.h, r);
    }
    /// Glass button: HTML `.gb` material (`rgba(18,24,44,.52)` fill, thin warm border).
    /// Active uses the HTML gold gradient `rgba(255,217,138,.55) -> rgba(214,150,50,.5)`.
    pub fn glass_button(&mut self, hit: &Hit, r: f32, active: bool) {
        if active {
            self.rounded_rect(hit.x, hit.y + 4.0, hit.w, hit.h, r + 3.0, rgba(0x000000, 0.10));
            self.rounded_rect(hit.x, hit.y, hit.w, hit.h, r, rgba(0xD69632, 0.80));
            self.rounded_rect(hit.x, hit.y, hit.w, hit.h * 0.55, r, rgba(0xFFD98A, 0.55));
            self.rounded_rect(hit.x, hit.y, hit.w, hit.h * 0.28, r, rgba(0xFFEAC0, 0.28));
            return;
        }
        self.rounded_rect(hit.x, hit.y + 4.0, hit.w, hit.h, r + 3.0, rgba(0x000000, 0.10));
        self.rounded_rect(hit.x, hit.y + 2.0, hit.w, hit.h, r + 1.0, rgba(0x000000, 0.12));
        self.rounded_rect(hit.x, hit.y, hit.w, hit.h, r, rgba(0xFFECBE, 0.22));
        self.rounded_rect(hit.x + 1.0, hit.y + 1.0, hit.w - 2.0, hit.h - 2.0, (r - 1.0).max(0.0), rgba(0x12182C, 0.52));
    }
    /// Gem orb: HTML `.ab` material, `radial-gradient(circle at 35% 30%, rgba(255,244,210,.28), rgba(30,36,60,.55))`,
    /// tinted by the element color; active/hold turns to the warm gold gradient.
    pub fn gem_orb(&mut self, hit: &Hit, s: f32, col: [f32; 3], active: bool, glow: f32) {
        let cx = hit.cx();
        let cy = hit.cy();
        let r = hit.r();
        if glow > 0.0 {
            self.circle(cx, cy, r + 9.0 * s, [col[0], col[1], col[2], 0.14 * glow], 28);
            self.circle(cx, cy, r + 4.5 * s, [col[0], col[1], col[2], 0.24 * glow], 28);
        }
        // Drop shadow `0 5px 16px rgba(0,0,0,.35)`.
        self.circle(cx, cy + 6.0 * s, r + 3.0 * s, rgba(0x000000, 0.14), 30);
        self.circle(cx, cy + 4.0 * s, r + 1.5 * s, rgba(0x000000, 0.22), 30);
        // 1px border.
        self.circle(cx, cy, r + 1.0 * s, rgba(0xFFECBE, 0.22), 32);
        if active {
            self.circle_radial(cx - r * 0.25, cy - r * 0.3, r * 1.28, rgba(0xFFECAA, 0.92), [0.863, 0.588, 0.157, 0.80], 32);
        } else {
            let inner = [0.15 + col[0] * 0.35, 0.17 + col[1] * 0.35, 0.28 + col[2] * 0.35, 0.72];
            let outer = [0.07 + col[0] * 0.42, 0.09 + col[1] * 0.42, 0.16 + col[2] * 0.42, 0.86];
            self.circle_radial(cx - r * 0.30, cy - r * 0.40, r * 1.55, inner, outer, 32);
            // Specular highlight of the radial gradient (light from 35% 30%).
            self.circle_radial(cx - r * 0.30, cy - r * 0.40, r * 0.75, [1.0, 0.96, 0.82, 0.30], [1.0, 0.96, 0.82, 0.0], 24);
        }
    }
    /// Rounded pill button with the HTML `.pill` glass material (radius 14).
    pub fn pill(&mut self, hit: &Hit, active: bool) {
        let r = 14.0f32.min(hit.h * 0.5);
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
