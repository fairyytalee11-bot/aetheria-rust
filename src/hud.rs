//! HUD, menus, sky, minimap and world-space labels. Pure geometry building.

use crate::game::{self, Game, Screen};
use crate::math::{clamp, rgba, V2, V3};
use crate::ui::{self, Btn, Hit, UiBatch};
use crate::world;

const TX: [f32; 4] = [1.0, 0.965, 0.90, 1.0];
const GOLD: [f32; 4] = [1.0, 0.86, 0.54, 1.0];
const AUGHT: [f32; 4] = [1.0, 0.80, 0.46, 1.0];
const DARK: [f32; 4] = [0.13, 0.08, 0.02, 1.0];
const GLASS: [f32; 4] = [0.88, 0.94, 1.0, 0.92];
const MUTED: [f32; 4] = [1.0, 0.97, 0.9, 0.62];

fn white_a(a: f32) -> [f32; 4] {
    [1.0, 0.97, 0.9, a]
}

pub fn draw_sky(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);
    let pal = &g.sky;
    let mid = h * 0.62;
    // Four-stop vertical gradient: deep zenith, upper sky, bright horizon band, ground haze.
    let top = [pal.top[0], pal.top[1], pal.top[2], 1.0];
    let hor = [pal.horizon[0], pal.horizon[1], pal.horizon[2], 1.0];
    let fog = [pal.fog[0], pal.fog[1], pal.fog[2], 1.0];
    let upper = [
        lerp_sky(pal.top[0], pal.horizon[0], 0.40),
        lerp_sky(pal.top[1], pal.horizon[1], 0.40),
        lerp_sky(pal.top[2], pal.horizon[2], 0.40),
        1.0,
    ];
    let low = [
        lerp_sky(pal.horizon[0], pal.fog[0], 0.45),
        lerp_sky(pal.horizon[1], pal.fog[1], 0.45),
        lerp_sky(pal.horizon[2], pal.fog[2], 0.45),
        1.0,
    ];
    ui.gradient_rect(0.0, 0.0, w, mid * 0.52, top, upper);
    ui.gradient_rect(0.0, mid * 0.52, w, mid * 0.34, upper, hor);
    ui.gradient_rect(0.0, mid * 0.86, w, mid * 0.14, hor, low);
    ui.gradient_rect(0.0, mid, w, h - mid, low, fog);

    // Sun and moon follow the same time-of-day angle as the world light.
    let ang = (g.time_of_day.rem_euclid(1.0) - 0.25) * std::f32::consts::TAU;
    let (sy, sx) = ang.sin_cos();
    let sun_x = w * (0.5 + sx * 0.40);
    let sun_y = mid * (1.02 - sy.max(-0.2) * 0.86);

    // Stars at night: size classes, colour tints, twinkle halos and a soft milky band.
    if pal.star_alpha > 0.02 {
        for i in 0..150 {
            let fx = ((i * 73 + 19) % 997) as f32 / 997.0;
            let fy = ((i * 131 + 47) % 991) as f32 / 991.0;
            let x = fx * w;
            let y = fy * fy * mid * 0.92;
            let tw = 0.60 + 0.40 * (g.time * (0.8 + (i % 7) as f32 * 0.17) + i as f32).sin().abs();
            let sz = if i % 11 == 0 { 2.5 } else if i % 4 == 0 { 1.7 } else { 1.05 };
            let tint = if i % 5 == 0 {
                [1.0, 0.92, 0.80]
            } else if i % 3 == 0 {
                [0.82, 0.90, 1.0]
            } else {
                [0.92, 0.95, 1.0]
            };
            if i % 11 == 0 {
                ui.circle(x, y, 3.4 * s, [tint[0], tint[1], tint[2], pal.star_alpha * tw * 0.14], 8);
            }
            ui.rect(x, y, sz, sz, [tint[0], tint[1], tint[2], pal.star_alpha * tw]);
        }
        let band = pal.star_alpha * 0.55;
        for i in 0..46 {
            let t = i as f32 / 45.0;
            let bx = (0.06 + t * 0.88) * w;
            let by = mid * (0.10 + t * 0.52) + (((i * 37) % 23) as f32 - 11.0) * 0.006 * mid;
            let r = (0.5 + ((i * 13) % 7) as f32 * 0.25) * s;
            ui.circle(bx, by, r * 4.0, [0.55, 0.66, 1.0, 0.035 * band], 8);
            ui.rect(bx, by, r * 0.9, r * 0.9, [0.85, 0.90, 1.0, 0.75 * band]);
        }
    }

    // Horizon band and wide warm bloom around the sun near the skyline.
    let glow = clamp(sy.max(0.0) + 0.25, 0.0, 1.0);
    let sc = pal.sun_color;
    if sy > -0.35 {
        let warm = clamp((sy + 0.35) / 0.55, 0.0, 1.0);
        ui.gradient_rect(
            0.0,
            mid * 0.72,
            w,
            mid * 0.28,
            [sc[0] * 0.70 + 0.20, sc[1] * 0.50 + 0.20, sc[2] * 0.42 + 0.22, 0.0],
            [sc[0] * 0.80 + 0.14, sc[1] * 0.58 + 0.16, sc[2] * 0.46 + 0.18, 0.34 * warm],
        );
        for (rx, ry, a) in [(0.70f32, 0.22f32, 0.09f32), (0.50, 0.15, 0.13), (0.34, 0.10, 0.18), (0.22, 0.07, 0.24)] {
            ui.ellipse(sun_x, sun_y, w * rx, h * ry, [sc[0] * 0.9 + 0.10, sc[1] * 0.75 + 0.14, sc[2] * 0.62 + 0.16, a * glow], 28);
        }
    }

    // Soft cloud banks in three depth layers. Clouds near the sun pick up its warm light.
    let dark_sky = pal.star_alpha > 0.35;
    let cloud_base = if dark_sky {
        [0.40, 0.46, 0.66]
    } else {
        [lerp_sky(pal.horizon[0], 1.0, 0.55), lerp_sky(pal.horizon[1], 1.0, 0.45), lerp_sky(pal.horizon[2], 1.0, 0.42)]
    };
    let cloud_lit = if dark_sky {
        [0.62, 0.68, 0.86]
    } else {
        [lerp_sky(sc[0], 1.0, 0.35), lerp_sky(sc[1], 0.94, 0.35), lerp_sky(sc[2], 0.86, 0.35)]
    };
    let drift = g.time * 0.0032 + g.time_of_day * 0.7;
    let sun_k = clamp(sy + 0.35, 0.0, 1.0);
    for c in 0..15 {
        let fi = c as f32;
        let layer = c % 3;
        let lf = layer as f32;
        let speed = 0.55 + lf * 0.30;
        let fx = (fi * 0.137 + 0.07 + drift * speed + lf * 0.21).rem_euclid(1.0);
        let cx = fx * w * 1.25 - w * 0.125;
        let cy = mid * (0.12 + lf * 0.095 + ((c * 7) % 3) as f32 * 0.035) + (fi * 1.7).sin() * mid * 0.015;
        let cw = w * (0.085 + (c % 4) as f32 * 0.028 + lf * 0.020);
        let ch = h * (0.016 + ((c / 3) % 2) as f32 * 0.007 + lf * 0.004);
        let a = if dark_sky { 0.14 + lf * 0.03 } else { 0.24 + lf * 0.05 };
        let near = (1.0 - ((cx - sun_x).abs() / (w * 0.45)).min(1.0)) * sun_k;
        let cc = [
            lerp_sky(cloud_base[0], cloud_lit[0], near * 0.75),
            lerp_sky(cloud_base[1], cloud_lit[1], near * 0.75),
            lerp_sky(cloud_base[2], cloud_lit[2], near * 0.75),
        ];
        let top_c = [lerp_sky(cc[0], 1.0, 0.40), lerp_sky(cc[1], 1.0, 0.36), lerp_sky(cc[2], 1.0, 0.30)];
        // Shaded underside, main body, side puffs and a bright sunlit crown.
        ui.ellipse(cx + cw * 0.06, cy + ch * 0.60, cw * 0.96, ch * 0.72, [cc[0] * 0.80, cc[1] * 0.82, cc[2] * 0.90, a * 0.72], 20);
        ui.ellipse(cx, cy, cw, ch, [cc[0], cc[1], cc[2], a], 22);
        ui.ellipse(cx - cw * 0.40, cy + ch * 0.42, cw * 0.62, ch * 0.80, [cc[0], cc[1], cc[2], a * 0.86], 18);
        ui.ellipse(cx + cw * 0.44, cy + ch * 0.30, cw * 0.54, ch * 0.70, [cc[0], cc[1], cc[2], a * 0.80], 18);
        ui.ellipse(cx + cw * 0.06, cy - ch * 0.42, cw * 0.58, ch * 0.78, [top_c[0], top_c[1], top_c[2], a * 0.92], 18);
        ui.ellipse(cx - cw * 0.34, cy - ch * 0.28, cw * 0.34, ch * 0.62, [top_c[0], top_c[1], top_c[2], a * 0.62], 14);
    }

    // Sun rays: long soft wedges that turn slowly; strongest when the sun is low.
    if sy > -0.18 {
        let lowk = clamp(1.0 - sy.abs() / 0.55, 0.0, 1.0);
        let rk = (0.35 + 0.65 * lowk) * clamp(sy + 0.18, 0.0, 1.0);
        if rk > 0.03 {
            let rc = [sc[0] * 0.95 + 0.08, sc[1] * 0.78 + 0.10, sc[2] * 0.60 + 0.12];
            for k in 0..9 {
                let fi = k as f32;
                let a0 = fi * 0.70 + g.time * 0.035 + (fi * 1.9).sin() * 0.18;
                let wd = 0.060 + 0.040 * (fi * 2.3).sin().abs();
                let len = w * (0.34 + 0.16 * (fi * 1.3).cos().abs());
                let (c0, s0) = (a0 - wd).sin_cos();
                let (c1, s1) = (a0 + wd).sin_cos();
                let p1 = [sun_x + c0 * len, sun_y + s0 * len * 0.62];
                let p2 = [sun_x + c1 * len, sun_y + s1 * len * 0.62];
                ui.tri([sun_x, sun_y], p1, p2, [rc[0], rc[1], rc[2], 0.075 * rk]);
            }
        }
    }

    if sy > -0.12 {
        let x = sun_x;
        let y = sun_y;
        let r = (15.0 + 9.0 * (1.0 - sy.max(0.0))) * s;
        let halo = clamp(sy + 0.30, 0.0, 1.0);
        for (m, a) in [(6.5f32, 0.05f32), (4.2, 0.08), (2.6, 0.14), (1.75, 0.20)] {
            ui.circle(x, y, r * m, [sc[0], sc[1] * 0.85, sc[2] * 0.64, a * halo], 26);
        }
        ui.circle(x, y, r * 1.10, [1.0, 0.88, 0.62, 0.50], 26);
        ui.circle(x, y, r, [1.0, 0.95, 0.78, 0.98], 26);
        ui.circle(x - r * 0.18, y - r * 0.18, r * 0.64, [1.0, 0.99, 0.90, 0.92], 22);
    }
    if sy < 0.10 {
        let x = w * (0.5 - sx * 0.34);
        let y = mid * (1.02 + sy * 0.86);
        let r = 13.0 * s;
        ui.circle(x, y, r * 3.0, [0.62, 0.74, 1.0, 0.06], 22);
        ui.circle(x, y, r * 1.9, [0.70, 0.80, 1.0, 0.10], 22);
        ui.circle(x, y, r, [0.92, 0.95, 1.0, 0.95], 26);
        ui.circle(x + r * 0.38, y - r * 0.22, r * 0.84, [pal.top[0] * 0.7 + 0.04, pal.top[1] * 0.7 + 0.05, pal.top[2] * 0.7 + 0.10, 1.0], 20);
        for (dx, dy, cr) in [(-0.30f32, -0.28f32, 0.20f32), (0.12, 0.34, 0.15), (-0.44, 0.20, 0.10), (0.44, -0.42, 0.09)] {
            ui.circle(x + dx * r, y + dy * r, cr * r, [0.80, 0.84, 0.94, 0.55], 10);
        }
    }
}

fn lerp_sky(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn draw_ui(g: &Game, ui: &mut UiBatch) {
    match g.screen {
        Screen::Title => draw_title(g, ui),
        Screen::Playing | Screen::Paused => {
            draw_hud(g, ui);
            if g.screen == Screen::Paused {
                draw_pause(g, ui);
            }
        }
    }
    if g.gfx_open {
        draw_gfx_panel(g, ui);
    }
}

// ---------------------------------------------------------------------------
// Deep graphics panel
// ---------------------------------------------------------------------------

fn draw_gfx_panel(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);
    ui.rect(0.0, 0.0, w, h, rgba(0x0C0804, 0.74));
    let (x, y, pw, ph) = ui::gfx_rect(w, h);
    ui.panel(x, y, pw, ph, 18.0 * s);
    ui.text_centered_shadow(x + pw * 0.5, y + 10.0 * s, 15.0 * s, [1.0, 0.90, 0.66, 1.0], "GRAPHICS", true);
    ui.text_centered(x + pw * 0.5, y + 27.0 * s, 6.6 * s, MUTED, "PRESET AND FINE TUNING - CHANGES APPLY LIVE");
    for hit in ui::gfx_buttons(w, h) {
        match hit.btn {
            Btn::GfxPreset(q) => {
                let qi = (q as usize).min(2);
                let on = g.quality.min(2) == qi;
                ui.glass_button(&hit, 9.0 * s, on);
                let col = if on { DARK } else { TX };
                ui.text_centered(hit.cx(), hit.cy() - 4.4 * s, 8.6 * s, col, game::QUALITY_NAMES[qi]);
            }
            Btn::GfxMinus(_) | Btn::GfxPlus(_) => {
                ui.glass_button(&hit, 7.0 * s, false);
                let cx = hit.cx();
                let cy = hit.cy();
                ui.line(cx - 4.5 * s, cy, cx + 4.5 * s, cy, 2.2 * s, TX);
                if matches!(hit.btn, Btn::GfxPlus(_)) {
                    ui.line(cx, cy - 4.5 * s, cx, cy + 4.5 * s, 2.2 * s, TX);
                }
            }
            Btn::GfxClose => {
                ui.gold_button(&hit, 10.0 * s);
                ui.text_centered_shadow(hit.cx(), hit.cy() - 5.2 * s, 10.5 * s, DARK, "DONE", true);
            }
            _ => {}
        }
    }
    let row_h = 28.0 * s;
    let mut ry = y + 74.0 * s;
    for r in 0..game::GFX_ROWS {
        if r % 2 == 1 {
            ui.rounded_rect(x + 12.0 * s, ry, pw - 24.0 * s, row_h - 2.0 * s, 6.0 * s, rgba(0xFFFFFF, 0.035));
        }
        ui.text(x + 18.0 * s, ry + 9.0 * s, 8.0 * s, TX, game::GFX_LABELS[r]);
        let val = g.gfx_row_value(r);
        ui.text_centered(x + pw - 62.0 * s, ry + 9.0 * s, 8.6 * s, GOLD, &val);
        ry += row_h;
    }
}

// ---------------------------------------------------------------------------
// Title
// ---------------------------------------------------------------------------

fn draw_title(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);

    // Pre-render wait: scrim, progress bar and seconds left.
    if let Some(p) = &g.prerender {
        ui.rect(0.0, 0.0, w, h, rgba(0x120C06, 0.78));
        let pw = (420.0 * s).min(w - 28.0);
        let ph = 132.0 * s;
        let px = (w - pw) * 0.5;
        let py = (h - ph) * 0.5;
        ui.panel(px, py, pw, ph, 16.0 * s);
        ui.text_centered_shadow(w * 0.5, py + 20.0 * s, 18.0 * s, [1.0, 0.92, 0.70, 1.0], "BUILDING WORLD", true);
        let sub = format!("PRE-RENDER TIME: UP TO {} S", p.total.round() as i32);
        ui.text_centered(w * 0.5, py + 50.0 * s, 8.4 * s, MUTED, &sub);
        let t = if p.total > 0.0 { 1.0 - (p.left / p.total).clamp(0.0, 1.0) } else { 1.0 };
        ui.bar(px + 28.0 * s, py + 72.0 * s, pw - 56.0 * s, 12.0 * s, t, rgba(0xF3CD7C, 1.0), rgba(0xF3CD7C, 1.0));
        let left = format!("{} S LEFT", p.left.max(0.0).ceil() as i32);
        ui.text_centered(w * 0.5, py + 96.0 * s, 8.0 * s, TX, &left);
        return;
    }

    // Soft darkening at the top and bottom keeps the logo readable over bright skies.
    ui.gradient_rect(0.0, 0.0, w, h * 0.30, rgba(0x120C06, 0.56), rgba(0x120C06, 0.0));
    ui.gradient_rect(0.0, h * 0.62, w, h * 0.38, rgba(0x120C06, 0.0), rgba(0x120C06, 0.70));

    // Logo.
    let tsize = (46.0 * s).min(w * 0.085).min(h * 0.14);
    let ty = (h * 0.045).max(8.0 * s);
    let cx = w * 0.5;
    // heraldic crest glow behind the logo
    ui.diamond(cx, ty + tsize * 0.55, tsize * 2.10, tsize * 0.66, rgba(0xFFD67A, 0.10));
    ui.diamond(cx, ty + tsize * 0.55, tsize * 1.20, tsize * 0.40, rgba(0xFFD67A, 0.08));
    ui.diamond(cx, ty + tsize * 0.55, tsize * 0.34, tsize * 0.34, rgba(0xFFE6A8, 0.16));
    // faint glow layers
    for (dx, dy, a) in [(0.0, 2.5 * s, 0.20), (-1.5 * s, 0.0, 0.10), (1.5 * s, 0.0, 0.10)] {
        let col = [1.0, 0.72, 0.30, a];
        let maxc = tx("AETHERIA", tsize);
        let _ = maxc;
        ui.text_centered(cx + dx, ty + dy, tsize, col, "AETHERIA");
    }
    ui.text_centered_shadow(cx, ty, tsize, [1.0, 0.92, 0.70, 1.0], "AETHERIA", true);
    // Thin accent strokes.
    let after = ty + tsize + 6.0 * s;
    ui.rect(cx - 86.0 * s, after, 58.0 * s, 1.5, rgba(0xF0C86E, 0.7));
    ui.rect(cx + 28.0 * s, after, 58.0 * s, 1.5, rgba(0xF0C86E, 0.7));
    ui.diamond(cx, after + 0.75, 5.0 * s, 5.0 * s, GOLD);
    ui.text_centered(cx, after + 9.0 * s, 8.2 * s, white_a(0.88), "AN OPEN-WORLD ACTION ADVENTURE");

    // Menu panel.
    let hits = ui::title_buttons(w, h, g.has_save);
    let Some(first) = hits.first() else { return };
    let mut minx = f32::MAX;
    let mut miny = f32::MAX;
    let mut maxx = f32::MIN;
    let mut maxy = f32::MIN;
    for hit in &hits {
        minx = minx.min(hit.x);
        miny = miny.min(hit.y);
        maxx = maxx.max(hit.x + hit.w);
        maxy = maxy.max(hit.y + hit.h);
    }
    let _ = first;
    ui.panel(minx - 14.0 * s, miny - 16.0 * s, maxx - minx + 28.0 * s, maxy - miny + 34.0 * s, 16.0 * s);

    for hit in &hits {
        let r = 11.0 * s;
        match hit.btn {
            Btn::Continue => {
                ui.gold_button(hit, r);
                ui.text_centered_shadow(hit.cx(), hit.cy() - 6.0 * s, 13.0 * s, DARK, "CONTINUE", true);
            }
            Btn::SeedPrev => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 8.0 * s, 16.0 * s, TX, "<");
            }
            Btn::SeedNext => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 8.0 * s, 16.0 * s, TX, ">");
            }
            Btn::SeedRandom => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 9.0 * s, TX, "RANDOM");
            }
            Btn::WorldSize => {
                ui.glass_button(hit, r, false);
                let label = format!("SIZE: {}", game::WORLD_SIZE_NAMES[g.world_size.min(3)]);
                ui.text_centered(hit.cx(), hit.cy() - 4.6 * s, 8.6 * s, TX, &label);
            }
            Btn::Isles => {
                ui.glass_button(hit, r, false);
                let label = format!("ISLES: {}", game::ISLES_NAMES[g.isles.min(2)]);
                ui.text_centered(hit.cx(), hit.cy() - 4.6 * s, 8.6 * s, GOLD, &label);
            }
            Btn::QualityLow | Btn::QualityMed | Btn::QualityHigh => {
                let qi = match hit.btn {
                    Btn::QualityLow => 0,
                    Btn::QualityMed => 1,
                    _ => 2,
                };
                let on = g.quality.min(2) == qi;
                ui.glass_button(hit, r, on);
                let col = if on { DARK } else { TX };
                ui.text_centered(hit.cx(), hit.cy() - 4.6 * s, 9.0 * s, col, game::QUALITY_NAMES[qi]);
            }
            Btn::GfxOpen => {
                ui.glass_button(hit, 9.0 * s, g.gfx_open);
                ui.text_centered(hit.cx(), hit.cy() - 4.2 * s, 8.2 * s, GOLD, "ADVANCED GRAPHICS  >");
            }
            Btn::PrePrev => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 7.5 * s, 14.0 * s, TX, "<");
            }
            Btn::PreNext => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 7.5 * s, 14.0 * s, TX, ">");
            }
            Btn::Create => {
                ui.gold_button(hit, r);
                let label = if g.has_save { "CREATE NEW WORLD" } else { "ENTER WORLD" };
                ui.text_centered_shadow(hit.cx(), hit.cy() - 7.5 * s, 13.5 * s, DARK, label, true);
            }
            _ => {}
        }
    }
    // Seed caption between the arrow buttons.
    let prev = hits.iter().find(|h| h.btn == Btn::SeedPrev);
    let next = hits.iter().find(|h| h.btn == Btn::SeedNext);
    let rand = hits.iter().find(|h| h.btn == Btn::SeedRandom);
    if let (Some(p), Some(n), Some(r)) = (prev, next, rand) {
        let lx = p.x + p.w + 8.0 * s;
        let rx = r.x - 8.0 * s;
        let mx = (lx + rx) * 0.5;
        ui.text_centered(mx, p.y + 4.0 * s, 7.8 * s, AUGHT, "WORLD SEED");
        let seed_txt = if g.seed_input == 0 { "0 - CLASSIC WORLD".to_string() } else { format!("{} - UNCHARTED REALM", g.seed_input) };
        ui.text_centered(mx, p.y + 16.0 * s, 10.5 * s, TX, &seed_txt);
        ui.text_centered(mx, p.y + 30.0 * s, 6.8 * s, MUTED, "CHANGE SEED WITH < > OR RANDOM");
        let _ = (n, r);
    }
    // Pre-render label between the arrow buttons.
    let pp = hits.iter().find(|h| h.btn == Btn::PrePrev);
    let pn = hits.iter().find(|h| h.btn == Btn::PreNext);
    if let (Some(a), Some(b)) = (pp, pn) {
        let mx = (a.x + a.w + b.x) * 0.5;
        let label = format!("PRE-RENDER: {} S", g.pre_secs.clamp(game::PRE_MIN, game::PRE_MAX));
        ui.text_centered(mx, a.y + 9.0 * s, 9.0 * s, TX, &label);
    }
    // The hint sits below the panel; skip it when the screen is too short.
    let cy = maxy + 30.0 * s;
    if cy + 9.0 * s < h - 26.0 * s {
        ui.text_centered(cx, cy, 7.8 * s, MUTED, "TOUCH TO MOVE, LOOK, FIGHT AND FLY");
    }

    // Footer.
    ui.text_centered(cx, h - 21.0 * s, 8.0 * s, white_a(0.72), "AETHERIA - NATIVE RUST EDITION");
    ui.text_centered(cx, h - 10.0 * s, 6.8 * s, white_a(0.42), "NO BROWSER. NO ENGINE. JUST RUST AND OPENGL ES.");
}

fn tx(_s: &str, _size: f32) -> f32 {
    0.0
}

// ---------------------------------------------------------------------------
// Pause
// ---------------------------------------------------------------------------

fn draw_pause(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);
    ui.rect(0.0, 0.0, w, h, rgba(0x120C06, 0.68));
    let pw = (424.0 * s).min(w - 20.0);
    let px = (w - pw) * 0.5;
    ui.panel(px, 8.0 * s, pw, h - 16.0 * s, 18.0 * s);
    let hits = ui::pause_buttons(w, h);
    let top = hits.first().map(|x| x.y).unwrap_or(70.0 * s);
    ui.text_centered_shadow(w * 0.5, top - 38.0 * s, 20.0 * s, [1.0, 0.89, 0.63, 1.0], "PAUSED", true);
    let sub = format!("LEVEL {}  -  {} KILLS  -  {} GOLD", g.player.lvl, g.player.kills, g.player.gold);
    ui.text_centered(w * 0.5, top - 16.0 * s, 7.8 * s, MUTED, &sub);

    for hit in &hits {
        let r = 11.0 * s;
        match hit.btn {
            Btn::Resume => {
                ui.gold_button(hit, r);
                ui.text_centered_shadow(hit.cx(), hit.cy() - 6.5 * s, 12.5 * s, DARK, "RESUME", true);
            }
            Btn::Save => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 10.0 * s, TX, "SAVE GAME");
            }
            Btn::Time => {
                ui.glass_button(hit, r, false);
                let label = format!("TIME: {}", game::time_label(g.time_of_day));
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 9.2 * s, GOLD, &label);
            }
            Btn::Sound => {
                ui.glass_button(hit, r, false);
                let label = if g.sound_on { "SOUND: ON" } else { "SOUND: OFF" };
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 10.0 * s, TX, label);
            }
            Btn::GfxOpen => {
                ui.glass_button(hit, r, g.gfx_open);
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 10.0 * s, GOLD, "GRAPHICS");
            }
            Btn::Quit => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 10.0 * s, TX, "SAVE AND QUIT TO TITLE");
            }
            _ => {}
        }
    }
    let last_bottom = hits.last().map(|x| x.y + x.h).unwrap_or(190.0 * s);
    let help_x = px + 16.0 * s;
    let help_y = last_bottom + 10.0 * s;
    ui.text(help_x, help_y, 7.8 * s, AUGHT, "HOW TO PLAY");
    let help = "MOVE: LEFT JOYSTICK.  LOOK: DRAG THE SCENE.\nATTACK: TAP OR HOLD FOR A FOUR-HIT COMBO.\nJUMP: ALSO RISES WHILE FLYING.  DODGE: QUICK DASH WITH BRIEF PROTECTION.\nSKILLS: EACH SKILL HAS ITS OWN GEM BUTTON AROUND THE ATTACK ORB. TAP TO CAST. HOLD METEOR, BOULDER, GLACIER ORB, THUNDER SPHERE OR DOOM TO CHARGE, THEN RELEASE.\nELEMENTS: TAP AN ELEMENT GEM AT THE BOTTOM CENTRE FOR FIRE, EARTH, FROST, STORM OR STRENGTH.\nEACH SKILL HAS ITS OWN COOLDOWN. SUPER SKILLS UNLOCK AT LEVEL 8 AND COST 70 MP.\nFLY AND SPRINT: TOGGLE ON THE LEFT.  VIEW: SWITCH THE CAMERA.  POTION: TOP-LEFT CHIP.\nGRAPHICS: SET RENDER, LOD, DETAIL AND GRASS DISTANCE, GRASS DENSITY, FOG, MOB LIMIT AND PARTICLES.\nWAYSTONES: STAND NEAR A BEACON AND TAP THE PROMPT TO REST.  ELDER MAREN: TALK AT DAWNREST.";
    let bottom = ui.wrapped(help_x, help_y + 10.0 * s, 6.6 * s, white_a(0.84), help, pw - 32.0 * s, 8.4 * s);
    if bottom < h - 16.0 * s {
        ui.text_centered(w * 0.5, h - 22.0 * s, 7.2 * s, white_a(0.45), "GAME PAUSED");
    }
}

// ---------------------------------------------------------------------------
// HUD
// ---------------------------------------------------------------------------

fn draw_hud(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);
    let p = &g.player;
    let max_hp = game::hp_max(p.lvl);
    let max_mp = game::mp_max(p.lvl);
    let need = if p.lvl >= game::MAXLV { 1 } else { game::xp_need(p.lvl) };

    // ---- stats panel (HTML #stats): rank tile, level + XP row, XP / HP / MP bars, gold / potion / kills ----
    let (sx0, sy0, spw, sph) = ui::stats_rect(w, h);
    ui.panel(sx0, sy0, spw, sph, 16.0 * s);
    let bx = sx0 + 8.0 * s;
    let by = sy0 + 8.0 * s;
    let bs = 46.0 * s;
    // rank tile: gold gradient with a soft glow
    ui.rounded_rect(bx - 3.0 * s, by - 3.0 * s, bs + 6.0 * s, bs + 6.0 * s, 16.0 * s, rgba(0xFFC85A, 0.16));
    ui.rounded_rect(bx, by + 1.5 * s, bs, bs, 14.0 * s, rgba(0x000000, 0.35));
    ui.rounded_rect(bx, by, bs, bs, 14.0 * s, rgba(0xE8A93C, 1.0));
    ui.rounded_rect(bx + 1.2 * s, by + 1.2 * s, bs - 2.4 * s, bs * 0.52, 12.0 * s, rgba(0xFFF0B8, 0.95));
    let rank = game::RANKS[game::rank_idx(p.lvl)];
    let rsize = 24.0 * s;
    ui.text_centered_shadow(bx + bs * 0.5, by + bs * 0.5 - rsize * 0.52, rsize, DARK, rank, true);

    let tx0 = bx + bs + 10.0 * s;
    let barw = sx0 + spw - 12.0 * s - tx0;
    ui.text_bold(tx0, sy0 + 7.0 * s, 11.0 * s, TX, &format!("LV {}", p.lvl));
    let xp_txt = if p.lvl >= game::MAXLV { "MAX".to_string() } else { format!("XP {}/{}", p.xp, need) };
    let xw = ui::text_width_ui(&xp_txt, 8.6 * s);
    ui.text(tx0 + barw - xw, sy0 + 9.0 * s, 8.6 * s, MUTED, &xp_txt);
    ui.bar(tx0, sy0 + 24.0 * s, barw, 7.0 * s, if p.lvl >= game::MAXLV { 1.0 } else { p.xp as f32 / need as f32 }, rgba(0xFFCF6A, 1.0), rgba(0xFFF1B0, 1.0));
    ui.bar(tx0, sy0 + 35.0 * s, barw, 15.0 * s, p.hp / max_hp, rgba(0xFF4F6A, 1.0), rgba(0xFF9AA8, 1.0));
    let hpt = format!("HP {:.0}/{:.0}", p.hp.ceil(), max_hp);
    ui.text_centered(tx0 + barw * 0.5, sy0 + 37.7 * s, 8.2 * s, [1.0, 1.0, 1.0, 0.96], &hpt);
    ui.bar(tx0, sy0 + 55.0 * s, barw, 15.0 * s, p.mp / max_mp, rgba(0x8A63FF, 1.0), rgba(0xD3B6FF, 1.0));
    let mpt = format!("MP {:.0}/{:.0}", p.mp.floor(), max_mp);
    ui.text_centered(tx0 + barw * 0.5, sy0 + 57.7 * s, 8.2 * s, [1.0, 1.0, 1.0, 0.96], &mpt);

    // bottom row: gold, potion chip, kills
    let row_y = sy0 + 76.0 * s;
    ui.diamond(tx0 + 4.5 * s, row_y + 4.8 * s, 4.0 * s, 4.0 * s, GOLD);
    ui.text(tx0 + 12.0 * s, row_y + 0.4 * s, 9.2 * s, GOLD, &format!("{}", p.gold));
    let ph = ui::potion_hit(w, h);
    let pot_on = p.pots > 0 && p.potion_cd <= 0.0 && p.hp < max_hp - 0.5;
    if pot_on {
        ui.rounded_rect(ph.x, ph.y, ph.w, ph.h, 7.0 * s, rgba(0x7A2A3A, 0.86));
        ui.rect_outline(ph.x, ph.y, ph.w, ph.h, 1.0, rgba(0xFF9AA8, 0.65));
    } else {
        ui.rounded_rect(ph.x, ph.y, ph.w, ph.h, 7.0 * s, rgba(0x2A2016, 0.55));
        ui.rect_outline(ph.x, ph.y, ph.w, ph.h, 1.0, rgba(0xFFECBE, 0.16));
    }
    ui.text_centered(ph.cx(), ph.cy() - 3.6 * s, 7.8 * s, if pot_on { [1.0, 0.92, 0.92, 1.0] } else { MUTED }, &format!("POTION {}", p.pots));
    let kt = format!("KILLS {}", p.kills);
    let kw = ui::text_width_ui(&kt, 8.4 * s);
    ui.text(sx0 + spw - 11.0 * s - kw, row_y + 0.6 * s, 8.4 * s, MUTED, &kt);

    // ---- top-right controls: TIME, SOUND, MENU ----
    for hit in ui::game_buttons(w, h, 0) {
        match hit.btn {
            Btn::Time => {
                ui.glass_button(&hit, 12.0 * s, false);
                ui.text_centered(hit.cx(), hit.cy() - 4.6 * s, 8.8 * s, TX, "TIME");
            }
            Btn::Sound => {
                ui.glass_button(&hit, 12.0 * s, g.sound_on);
                let col = if g.sound_on { DARK } else { TX };
                ui.text_centered(hit.cx(), hit.cy() - 4.6 * s, 8.6 * s, col, if g.sound_on { "SOUND ON" } else { "SOUND" });
            }
            Btn::Pause => {
                ui.glass_button(&hit, 12.0 * s, false);
                let ix = hit.x + 11.0 * s;
                ui.rect(ix, hit.cy() - 5.0 * s, 2.6 * s, 10.0 * s, TX);
                ui.rect(ix + 4.4 * s, hit.cy() - 5.0 * s, 2.6 * s, 10.0 * s, TX);
                ui.text(hit.x + 25.0 * s, hit.cy() - 4.6 * s, 8.8 * s, TX, "MENU");
            }
            _ => {}
        }
    }

    // ---- FPS counter (refreshed every 3 seconds), beside the minimap ----
    {
        let (mx, my, _) = ui::minimap_rect(w, h);
        let label = if g.fps > 0 { format!("FPS {}", g.fps) } else { "FPS --".to_string() };
        let fw = ui::text_width_ui(&label, 8.0 * s);
        let fx = mx - 8.0 * s - fw;
        let fy = my + 5.0 * s;
        ui.rounded_rect(fx - 6.0 * s, fy - 3.0 * s, fw + 12.0 * s, 14.0 * s, 6.0 * s, rgba(0x1E140C, 0.62));
        ui.text_shadow(fx, fy, 8.0 * s, [0.72, 0.95, 0.82, 0.95], &label, false);
    }

    // ---- minimap ----
    draw_minimap(g, ui);

    // ---- top centre: location and objective ----
    let loc = g.region_name.clone().unwrap_or_else(|| "THE WILDS".to_string());
    let loc_up = loc.to_uppercase();
    let lw = ui::text_width_ui(&loc_up, 10.5 * s);
    let pillw = (lw + 28.0 * s).max(110.0 * s);
    let pillx = w * 0.5 - pillw * 0.5;
    ui.rounded_rect(pillx, 10.0 * s, pillw, 23.0 * s, 11.0 * s, rgba(0xFFECBE, 0.22));
    ui.rounded_rect(pillx + 1.0, 11.0 * s, pillw - 2.0, 21.0 * s, 10.0 * s, rgba(0x1E140C, 0.72));
    ui.text_centered_shadow(w * 0.5, 15.2 * s, 10.5 * s, GOLD, &loc_up, true);
    let objective = match g.quest {
        0 => "TALK TO ELDER MAREN AT DAWNREST".to_string(),
        1 => format!("QUEST: DEFEAT GLOOMTUSKS {}/{}", g.quest_kills.min(game::QUEST_GOAL), game::QUEST_GOAL),
        2 => "QUEST: CLAIM YOUR REWARD FROM ELDER MAREN".to_string(),
        _ => format!("EXPLORE THE WILDS  -  SEED {}", g.seed_input),
    };
    ui.text_centered_shadow(w * 0.5, 36.0 * s, 8.4 * s, white_a(0.9), &objective, false);

    // ---- target health bar ----
    let mut target: Option<(usize, f32)> = None;
    for (i, e) in g.enemies.iter().enumerate() {
        if !e.alive {
            continue;
        }
        let d = e.pos.dist_xz(p.pos);
        if d < 30.0 && (e.chasing || e.hp < e.max_hp) {
            if target.map(|(_, bd)| d < bd).unwrap_or(true) {
                target = Some((i, d));
            }
        }
    }
    if let Some((i, _)) = target {
        let e = &g.enemies[i];
        let tw = (320.0 * s).min(w * 0.40);
        let tx = w * 0.5 - tw * 0.5;
        let ty = 56.0 * s;
        ui.panel(tx - 10.0 * s, ty, tw + 20.0 * s, 42.0 * s, 16.0 * s);
        ui.text_centered_shadow(w * 0.5, ty + 6.0 * s, 8.2 * s, [1.0, 0.86, 0.80, 1.0], &format!("{}  LV {}", e.kind.name(), e.lvl), false);
        ui.bar(tx, ty + 21.0 * s, tw, 12.0 * s, e.hp / e.max_hp, rgba(0xFF4F6A, 1.0), rgba(0xFF9AA8, 1.0));
        ui.text_centered(tx + tw * 0.5, ty + 23.4 * s, 7.2 * s, [1.0, 1.0, 1.0, 0.95], &format!("{:.0}/{:.0}", e.hp.ceil(), e.max_hp));
    }

    // ---- action orbs, skill gem arc and element runes (fantasy gem UI) ----
    let elem = game::ELEMENTS[p.el];
    let n_skills = elem.skills.len();
    let tau = std::f32::consts::TAU;
    let half_pi = std::f32::consts::FRAC_PI_2;
    for hit in ui::game_buttons(w, h, n_skills) {
        let r = hit.r();
        let cx = hit.cx();
        let cy = hit.cy();
        match hit.btn {
            Btn::Pause | Btn::Time | Btn::Sound => {}
            Btn::Attack => {
                let hold = g.is_button_held(Btn::Attack);
                let col = if hold { [1.0, 0.84, 0.46] } else { [1.0, 0.64, 0.26] };
                ui.gem_orb(&hit, s, col, hold, if hold { 1.7 } else { 0.9 });
                // crossed blades with dark hilts and bright steel
                let oy = -4.0 * s;
                for sxg in [-1.0f32, 1.0] {
                    ui.line(cx + sxg * 13.0 * s, cy - 17.0 * s + oy, cx - sxg * 13.0 * s, cy + 3.0 * s + oy, 4.0 * s, [0.28, 0.16, 0.07, 0.96]);
                    ui.line(cx + sxg * 13.0 * s, cy - 17.0 * s + oy, cx - sxg * 13.0 * s, cy + 3.0 * s + oy, 2.2 * s, [1.0, 0.98, 0.90, 0.98]);
                    ui.line(cx + sxg * 11.5 * s, cy - 14.5 * s + oy, cx + sxg * 16.5 * s, cy - 8.5 * s + oy, 3.2 * s, [0.42, 0.26, 0.12, 0.96]);
                }
                ui.text_centered_shadow(cx, cy + 18.5 * s, 8.6 * s, [1.0, 0.98, 0.90, 1.0], "ATTACK", true);
            }
            Btn::Jump => {
                let hold = g.is_button_held(Btn::Jump);
                ui.gem_orb(&hit, s, if hold { [1.0, 0.86, 0.48] } else { [0.90, 0.84, 0.68] }, hold, if hold { 1.5 } else { 0.35 });
                let fg = if hold { DARK } else { TX };
                let iy = cy - 5.0 * s;
                ui.line(cx - 7.5 * s, iy + 4.0 * s, cx, iy - 4.0 * s, 2.8 * s, fg);
                ui.line(cx + 7.5 * s, iy + 4.0 * s, cx, iy - 4.0 * s, 2.8 * s, fg);
                ui.line(cx - 7.5 * s, iy + 10.5 * s, cx, iy + 2.5 * s, 2.0 * s, [fg[0], fg[1], fg[2], 0.55 * fg[3]]);
                ui.line(cx + 7.5 * s, iy + 10.5 * s, cx, iy + 2.5 * s, 2.0 * s, [fg[0], fg[1], fg[2], 0.55 * fg[3]]);
                ui.text_centered(cx, cy + 11.0 * s, 6.4 * s, if hold { DARK } else if p.fly { GOLD } else { TX }, if p.fly { "RISE" } else { "JUMP" });
            }
            Btn::Dodge => {
                ui.gem_orb(&hit, s, [0.58, 0.84, 1.0], false, 0.35);
                let iy = cy - 4.0 * s;
                for k in 0..2 {
                    let ox = (k as f32 - 0.5) * 9.0 * s;
                    ui.line(cx + ox + 4.0 * s, iy - 5.0 * s, cx + ox - 3.0 * s, iy, 2.6 * s, TX);
                    ui.line(cx + ox + 4.0 * s, iy + 5.0 * s, cx + ox - 3.0 * s, iy, 2.6 * s, TX);
                }
                if p.dodge_cd > 0.0 {
                    let frac = (p.dodge_cd / 0.85).clamp(0.0, 1.0);
                    ui.arc(cx, cy, r - 1.0 * s, -half_pi, -half_pi + tau * (1.0 - frac), 2.8 * s, rgba(0x9FDFFF, 0.9), 28);
                    ui.text_centered(cx, cy + 10.5 * s, 6.2 * s, TX, &format!("{:.1}", p.dodge_cd));
                } else {
                    ui.text_centered(cx, cy + 10.5 * s, 6.4 * s, TX, "DASH");
                }
            }
            Btn::SkillAt(i) => {
                let si = i as usize;
                if si >= n_skills {
                    continue;
                }
                let sk = elem.skills[si];
                let slot = game::SKILL_OFF[p.el] + si;
                let cd = p.sk_cd[slot];
                let cd_max = p.sk_cd_max[slot];
                let locked = sk.super_skill && p.lvl < 8;
                let can = p.mp >= sk.mp && cd <= 0.0 && !locked;
                let c = elem.color;
                let charging = g.charge.filter(|(e, s2, _)| *e == p.el && *s2 == si);
                ui.gem_orb(&hit, s, c, can, if can { 1.0 } else { 0.42 });
                if !can {
                    ui.circle(cx, cy, r, rgba(0x120C06, 0.44), 26);
                }
                skill_icon(ui, cx, cy - 4.0 * s, s, sk.id, if locked { [1.0, 0.86, 0.6] } else { [1.0, 0.98, 0.92] }, if can { 0.98 } else { 0.66 });
                if locked {
                    ui.text_centered_shadow(cx, cy + 11.0 * s, 6.0 * s, GOLD, "LV 8", true);
                } else {
                    ui.text_centered_shadow(cx, cy + 11.0 * s, 6.2 * s, [1.0, 1.0, 1.0, 0.95], &format!("{} MP", sk.mp as i32), false);
                }
                if let Some((_, _, t)) = charging {
                    let frac = (t / 1.15).clamp(0.0, 1.0);
                    ui.arc(cx, cy, r + 2.5 * s, -half_pi, -half_pi + tau * frac, 3.2 * s, [1.0, 0.95, 0.72, 0.95], 30);
                    ui.text_centered_shadow(cx, cy - r - 13.0 * s, 6.4 * s, GOLD, "RELEASE", true);
                } else if cd > 0.0 {
                    let frac = (cd / cd_max.max(0.1)).clamp(0.0, 1.0);
                    ui.arc(cx, cy, r - 1.5 * s, -half_pi, -half_pi + tau * frac, 3.0 * s, rgba(0xFFFFFF, 0.8), 30);
                    ui.circle(cx, cy, r * 0.70, rgba(0x120C06, 0.72), 26);
                    ui.text_centered_shadow(cx, cy - 5.5 * s, 11.0 * s, TX, &format!("{:.1}", cd), true);
                }
            }
            Btn::ElemAt(i) => {
                let ei = i as usize;
                if ei >= game::ELEMENTS.len() {
                    continue;
                }
                let e = game::ELEMENTS[ei];
                let on = ei == p.el;
                ui.gem_orb(&hit, s, e.color, on, if on { 1.3 } else { 0.22 });
                if !on {
                    ui.circle(cx, cy, r * 0.94, rgba(0x120C06, 0.40), 24);
                }
                elem_icon(ui, cx, cy - 0.5 * s, s, ei, if on { [1.0, 0.98, 0.90] } else { [e.color[0] * 0.7 + 0.3, e.color[1] * 0.7 + 0.3, e.color[2] * 0.7 + 0.3] }, if on { 1.0 } else { 0.80 });
                if on {
                    ui.diamond(cx, cy - r - 9.0 * s, 3.0 * s, 4.0 * s, GOLD);
                }
            }
            Btn::Fly => {
                ui.pill(&hit, p.fly);
                let col = if p.fly { DARK } else { TX };
                ui.text(hit.x + 12.0 * s, hit.cy() - 4.6 * s, 8.8 * s, col, "FLY");
                let st = if p.fly { "ON" } else { "OFF" };
                let sw = ui::text_width_ui(st, 8.2 * s);
                ui.text(hit.x + hit.w - 12.0 * s - sw, hit.cy() - 4.4 * s, 8.2 * s, col, st);
            }
            Btn::Sprint => {
                ui.pill(&hit, p.sprint);
                let col = if p.sprint { DARK } else { TX };
                ui.text(hit.x + 12.0 * s, hit.cy() - 4.6 * s, 8.8 * s, col, "SPRINT");
                let st = if p.sprint { "ON" } else { "OFF" };
                let sw = ui::text_width_ui(st, 8.2 * s);
                ui.text(hit.x + hit.w - 12.0 * s - sw, hit.cy() - 4.4 * s, 8.2 * s, col, st);
            }
            _ => {}
        }
    }
    // Name of the active element above the rune row.
    {
        let label = format!("{}  -  {} SKILLS", elem.name, n_skills);
        ui.text_centered_shadow(w * 0.5, h - 72.0 * s, 7.0 * s, [elem.color[0] * 0.5 + 0.5, elem.color[1] * 0.5 + 0.5, elem.color[2] * 0.5 + 0.5, 0.95], &label, false);
    }
    // View pill: lowest pill in the left stack.
    {
        let vh = ui::view_hit(w, h);
        ui.pill(&vh, false);
        ui.text(vh.x + 12.0 * s, vh.cy() - 4.6 * s, 8.8 * s, TX, "VIEW");
        let vt = format!("{}", g.cam_view);
        let vw = ui::text_width_ui(&vt, 8.2 * s);
        ui.text(vh.x + vh.w - 12.0 * s - vw, vh.cy() - 4.4 * s, 8.2 * s, GOLD, &vt);
    }

    // ---- joystick (HTML #joy): 132 px ring with a gold knob at 35% / 30% light ----
    if !g.dialogue_open && p.dead_t <= 0.0 {
        let (jx, jy) = ui::joy_center(w, h, s);
        let jr = ui::joy_radius(s);
        ui.circle(jx, jy, jr, rgba(0xFFECBE, 0.10), 36);
        ui.circle(jx, jy, jr * 0.62, rgba(0xFFECBE, 0.05), 28);
        ui.ring(jx, jy, jr + 2.0 * s, jr, rgba(0x3A2A10, 0.78), 36);
        ui.ring(jx, jy, jr - 1.2 * s, jr - 3.0 * s, rgba(0xE6BE62, 0.72), 36);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
            ui.diamond(jx + a.cos() * jr, jy + a.sin() * jr, 3.4 * s, 3.4 * s, rgba(0xF2CE7A, 0.95));
        }
        let kx = jx + g.joy.x * jr * 0.44;
        let ky = jy - g.joy.y * jr * 0.44;
        ui.circle(kx, ky + 2.5 * s, jr * 0.43, rgba(0x000000, 0.38), 26);
        ui.circle_radial(kx, ky, jr * 0.42, rgba(0xFFF2C4, 0.96), rgba(0xD99A35, 0.96), 28);
        if grp_alpha(g.joy) < 0.05 {
            ui.text_centered(jx, jy - 4.0 * s, 6.8 * s, white_a(0.5), "MOVE");
        }
    }

    // ---- interaction prompt (HTML #prompt): glass card 150 px above the bottom ----
    if let Some(it) = &g.interact {
        if !g.dialogue_open && p.dead_t <= 0.0 {
            let hit = ui::interact_hit(w, h);
            let label = match it {
                game::Interact::Elder => "TALK TO ELDER MAREN",
                game::Interact::Rest(_) => "REST AT WAYSTONE",
                game::Interact::Teleport(_) => "TELEPORT TO DAWNREST",
            };
            let tw = (ui::text_width_ui(label, 9.8 * s) + 34.0 * s).max(hit.w);
            let px = w * 0.5 - tw * 0.5;
            ui.panel(px, hit.y, tw, hit.h, 14.0 * s);
            ui.text_centered_shadow(w * 0.5, hit.y + 14.6 * s, 9.8 * s, [1.0, 0.92, 0.70, 1.0], label, true);
        }
    }

    // ---- waypoint direction marker when outside a settlement ----
    if g.region_name.is_none() && g.quest != 3 && p.dead_t <= 0.0 && !g.dialogue_open {
        let dx = g.dawn_site.pad_x - p.pos.x;
        let dz = g.dawn_site.pad_z - p.pos.z;
        let dist = (dx * dx + dz * dz).sqrt();
        if dist > 90.0 {
            let ang = dx.atan2(dz) - g.cam_yaw;
            let mx = w * 0.5 - ang.sin() * 58.0 * s;
            let my = 64.0 * s;
            let c = [0.55, 1.0, 0.92, 0.85];
            ui.diamond(mx, my, 5.0 * s, 7.0 * s, c);
            ui.text_centered(mx, my + 10.0 * s, 7.2 * s, white_a(0.72), &format!("DAWNREST {}M", dist as i32));
        }
    }

    // ---- low health vignette ----
    let hp_t = (p.hp / max_hp).clamp(0.0, 1.0);
    if hp_t < 0.32 && p.dead_t <= 0.0 {
        let a = (1.0 - hp_t / 0.32) * 0.35;
        ui.gradient_rect(0.0, 0.0, w * 0.16, h, rgba(0x8A0A12, a), rgba(0x8A0A12, 0.0));
        // right edge: mirror by drawing with swapped colors via triangles
        let x0 = w * 0.84;
        ui.vert(x0, 0.0, rgba(0x8A0A12, 0.0));
        ui.vert(w, 0.0, rgba(0x8A0A12, a));
        ui.vert(w, h, rgba(0x8A0A12, a));
        ui.vert(x0, 0.0, rgba(0x8A0A12, 0.0));
        ui.vert(w, h, rgba(0x8A0A12, a));
        ui.vert(x0, h, rgba(0x8A0A12, 0.0));
    }

    // ---- floating combat text ----
    for f in &g.floaters {
        let Some(sp) = g.view_proj.project(f.pos, w, h) else { continue };
        if sp.x < -40.0 || sp.x > w + 40.0 || sp.y < -30.0 || sp.y > h + 30.0 {
            continue;
        }
        let a = (f.life / 0.35).clamp(0.0, 1.0) * f.color[3];
        let size = if f.big { 17.0 * s } else { 12.5 * s };
        let col = [f.color[0], f.color[1], f.color[2], a];
        let maxc = tx("", size);
        let _ = maxc;
        ui.text_centered_shadow(sp.x, sp.y - size * 0.5, size, col, &f.text, f.big);
    }

    // ---- enemy health bars ----
    for e in &g.enemies {
        if !e.alive {
            continue;
        }
        let head = V3::new(e.pos.x, e.pos.y + e.height + 0.25, e.pos.z);
        let Some(sp) = g.view_proj.project(head, w, h) else { continue };
        if sp.x < 0.0 || sp.x > w || sp.y < 0.0 || sp.y > h {
            continue;
        }
        let frac = (e.hp / e.max_hp).clamp(0.0, 1.0);
        let bw = 46.0 * s;
        let bh = 5.0 * s;
        let bx = sp.x - bw * 0.5;
        let by = sp.y - 14.0 * s;
        ui.rounded_rect(bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0, 3.0 * s, rgba(0x1E140C, 0.85));
        ui.rounded_rect(bx, by, bw, bh, 2.5 * s, rgba(0x2A1018, 0.9));
        ui.rounded_rect(bx, by, bw * frac, bh, 2.5 * s, rgba(0xE04040, 0.95));
        if frac > 0.15 {
            ui.rounded_rect(bx + 1.0, by + 1.0, (bw * frac - 2.0).max(0.0), bh * 0.35, 1.5 * s, rgba(0xFF9090, 0.5));
        }
    }

    // ---- toasts (HTML #toasts): glass pills below the location and target bars ----
    let mut ty = 104.0 * s;
    for (msg, t) in &g.toasts {
        let a = ((*t / 0.35).clamp(0.0, 1.0) * (1.0 - ((*t - 3.0).max(0.0) / 0.5).clamp(0.0, 1.0))).max(0.0);
        let tw = ui::text_width_ui(msg, 9.2 * s);
        let bw = tw + 28.0 * s;
        let bx = w * 0.5 - bw * 0.5;
        ui.rounded_rect(bx, ty, bw, 30.0 * s, 12.0 * s, rgba(0xFFECBE, 0.30 * a));
        ui.rounded_rect(bx + 1.0, ty + 1.0, bw - 2.0, 28.0 * s, 11.0 * s, rgba(0x1E1610, 0.72 * a));
        ui.text_centered(w * 0.5, ty + 9.6 * s, 9.2 * s, white_a(0.95 * a), msg);
        ty += 36.0 * s;
    }

    // ---- centre banner ----
    if g.banner_t > 0.0 && !g.banner_title.is_empty() {
        let el = g.banner_dur - g.banner_t;
        let a = ((g.banner_t / 0.45).clamp(0.0, 1.0) * (el / 0.25).clamp(0.0, 1.0)).max(0.0);
        let by = h * 0.29;
        let ts = 27.0 * s;
        // shadow band
        ui.gradient_rect(0.0, by - 8.0 * s, w, 62.0 * s, rgba(0x120C06, 0.0), rgba(0x120C06, 0.34 * a));
        ui.gradient_rect(0.0, by + 54.0 * s, w, 26.0 * s, rgba(0x120C06, 0.34 * a), rgba(0x120C06, 0.0));
        ui.text_centered_shadow(w * 0.5, by, ts, [1.0, 0.89, 0.63, a], &g.banner_title, true);
        if !g.banner_sub.is_empty() {
            ui.text_centered_shadow(w * 0.5, by + ts + 9.0 * s, 9.4 * s, white_a(0.9 * a), &g.banner_sub, false);
        }
        let lw = (ts * 0.45).max(60.0 * s);
        ui.rect(w * 0.5 - ts * 3.0 - lw, by + ts * 0.52, lw, 1.5, [1.0, 0.82, 0.46, a * 0.7]);
        ui.rect(w * 0.5 + ts * 3.0, by + ts * 0.52, lw, 1.5, [1.0, 0.82, 0.46, a * 0.7]);
    }

    // ---- screen flash ----
    if g.flash_t > 0.0 && g.flash_dur > 0.0 {
        let a = (g.flash_t / g.flash_dur).clamp(0.0, 1.0) * g.flash_col[3];
        ui.rect(0.0, 0.0, w, h, [g.flash_col[0], g.flash_col[1], g.flash_col[2], a]);
        // Impact lines overlay (matches the HTML #lines element).
        if g.flash_col[3] >= 0.3 {
            let la = (g.flash_t / g.flash_dur).clamp(0.0, 1.0) * 0.85;
            let cx = w * 0.5;
            let cy = h * 0.5;
            let ang: f32 = 0.12;
            let len = w * 1.35;
            let (ca, sa) = (ang.cos(), ang.sin());
            let x0 = cx - ca * len * 0.5;
            let y0 = cy - sa * len * 0.5;
            let x1 = cx + ca * len * 0.5;
            let y1 = cy + sa * len * 0.5;
            ui.line(x0, y0, x1, y1, 2.0 * s, [1.0, 0.98, 0.85, la]);
        }
    }

    // ---- defeated overlay ----
    if p.dead_t > 0.0 {
        ui.rect(0.0, 0.0, w, h, rgba(0x09040A, 0.45));
        ui.text_centered_shadow(w * 0.5, h * 0.54, 12.0 * s, [1.0, 0.86, 0.82, 0.95], "RETURNING TO THE LAST WAYPOINT...", true);
    }

    // ---- dialogue card ----
    if g.dialogue_open {
        draw_dialogue(g, ui);
    }
}

fn grp_alpha(v: V2) -> f32 {
    (v.x * v.x + v.y * v.y).sqrt()
}

/// Round action button (HTML `.ab`): soft glow, thin cream border, radial gradient at 35% / 30%,
/// drop shadow and a light top-left rim.
fn ab_orb(ui: &mut UiBatch, hit: &Hit, s: f32, inner: [f32; 4], outer: [f32; 4], glow: [f32; 4]) {
    let cx = hit.cx();
    let cy = hit.cy();
    let r = hit.r();
    if glow[3] > 0.0 {
        ui.circle(cx, cy, r + 6.0 * s, [glow[0], glow[1], glow[2], glow[3] * 0.45], 26);
        ui.circle(cx, cy, r + 2.5 * s, [glow[0], glow[1], glow[2], glow[3] * 0.75], 26);
    }
    ui.circle(cx, cy + 3.0 * s, r, rgba(0x000000, 0.34), 30);
    ui.circle(cx, cy, r + 1.2 * s, rgba(0xFFECBE, 0.42), 30);
    ui.circle_radial(cx, cy, r, inner, outer, 30);
    ui.arc(cx, cy, r * 0.78, -2.75, -1.25, 1.4 * s, [1.0, 1.0, 1.0, 0.14], 12);
}

/// Unique glyph for every skill id in game::ELEMENTS. Drawn inside the skill gem orb.
fn skill_icon(ui: &mut UiBatch, cx: f32, cy: f32, s: f32, id: &str, col: [f32; 3], alpha: f32) {
    let c = [col[0], col[1], col[2], alpha];
    let dark = [0.12, 0.08, 0.04, 0.88 * alpha];
    let k = s;
    match id {
        "meteor" => {
            ui.circle(cx + 3.5 * k, cy + 2.5 * k, 4.2 * k, c, 10);
            ui.line(cx - 6.0 * k, cy - 6.0 * k, cx + 1.0 * k, cy + 0.5 * k, 2.0 * k, c);
            ui.line(cx - 1.0 * k, cy - 7.5 * k, cx + 3.5 * k, cy - 2.0 * k, 1.6 * k, c);
            ui.line(cx - 7.5 * k, cy - 1.0 * k, cx - 2.5 * k, cy + 3.0 * k, 1.6 * k, c);
        }
        "nova" => {
            ui.ring(cx, cy, 8.0 * k, 5.4 * k, c, 16);
            ui.circle(cx, cy, 3.0 * k, c, 10);
            ui.diamond(cx, cy - 10.0 * k, 2.2 * k, 2.8 * k, c);
        }
        "apoc" => {
            ui.circle(cx - 5.0 * k, cy - 4.0 * k, 2.6 * k, c, 8);
            ui.circle(cx + 4.0 * k, cy - 1.0 * k, 2.2 * k, c, 8);
            ui.circle(cx, cy + 4.5 * k, 3.4 * k, c, 10);
            ui.line(cx - 8.0 * k, cy - 8.5 * k, cx - 3.5 * k, cy - 4.5 * k, 1.4 * k, c);
            ui.line(cx + 1.0 * k, cy - 6.5 * k, cx + 5.0 * k, cy - 2.5 * k, 1.4 * k, c);
            ui.line(cx - 4.0 * k, cy - 1.0 * k, cx - 0.5 * k, cy + 2.5 * k, 1.4 * k, c);
        }
        "doom" => {
            ui.circle(cx, cy, 8.0 * k, [0.06, 0.04, 0.10, 0.95 * alpha], 16);
            ui.ring(cx, cy, 8.8 * k, 7.0 * k, c, 18);
            ui.circle(cx, cy, 2.4 * k, [0.70, 0.55, 1.0, 0.9 * alpha], 10);
        }
        "boulder" => {
            ui.tri([cx, cy - 8.5 * k], [cx + 7.5 * k, cy - 3.0 * k], [cx + 4.5 * k, cy + 6.5 * k], c);
            ui.tri([cx, cy - 8.5 * k], [cx + 4.5 * k, cy + 6.5 * k], [cx - 4.0 * k, cy + 6.5 * k], c);
            ui.tri([cx, cy - 8.5 * k], [cx - 4.0 * k, cy + 6.5 * k], [cx - 7.5 * k, cy - 3.0 * k], c);
            ui.line(cx - 4.0 * k, cy - 1.0 * k, cx + 2.0 * k, cy + 2.5 * k, 1.4 * k, dark);
            ui.line(cx + 2.0 * k, cy - 3.5 * k, cx + 4.0 * k, cy + 1.5 * k, 1.2 * k, dark);
        }
        "spikes" => {
            for i in -1..=1 {
                let ox = i as f32 * 5.6 * k;
                let hh = if i == 0 { 9.0 } else { 6.5 };
                ui.tri([cx + ox, cy - hh * k], [cx + ox + 2.8 * k, cy + 6.0 * k], [cx + ox - 2.8 * k, cy + 6.0 * k], c);
            }
            ui.line(cx - 9.0 * k, cy + 6.4 * k, cx + 9.0 * k, cy + 6.4 * k, 1.6 * k, dark);
        }
        "quake" => {
            ui.line(cx - 9.0 * k, cy + 2.0 * k, cx - 4.0 * k, cy - 3.0 * k, 2.0 * k, c);
            ui.line(cx - 4.0 * k, cy - 3.0 * k, cx, cy + 3.0 * k, 2.0 * k, c);
            ui.line(cx, cy + 3.0 * k, cx + 4.0 * k, cy - 3.0 * k, 2.0 * k, c);
            ui.line(cx + 4.0 * k, cy - 3.0 * k, cx + 9.0 * k, cy + 2.0 * k, 2.0 * k, c);
            ui.diamond(cx, cy - 6.5 * k, 2.2 * k, 3.0 * k, c);
        }
        "glacier" => {
            ui.diamond(cx, cy, 5.6 * k, 9.0 * k, c);
            ui.line(cx, cy - 8.0 * k, cx, cy + 8.0 * k, 1.2 * k, dark);
            ui.line(cx - 4.2 * k, cy, cx + 4.2 * k, cy, 1.2 * k, dark);
            ui.line(cx - 2.6 * k, cy - 3.4 * k, cx + 2.6 * k, cy - 3.4 * k, 1.0 * k, [1.0, 1.0, 1.0, 0.5 * alpha]);
        }
        "frostnova" => snowflake(ui, cx, cy, 8.4 * k, 1.7 * k, c),
        "zero" => {
            snowflake(ui, cx, cy, 6.8 * k, 1.5 * k, c);
            ui.diamond(cx, cy, 3.2 * k, 3.2 * k, [1.0, 1.0, 1.0, 0.9 * alpha]);
        }
        "thunder" => bolt(ui, cx, cy, 8.6 * k, c),
        "cyclone" => {
            for i in 0..3 {
                let rr = (2.8 + i as f32 * 2.6) * k;
                let a0 = -2.4 + i as f32 * 0.5;
                ui.arc(cx, cy - i as f32 * 1.6 * k, rr, a0, a0 + 3.6, 1.8 * k, c, 12);
            }
        }
        "wrath" => {
            ui.line(cx - 8.0 * k, cy - 7.0 * k, cx + 8.0 * k, cy - 7.0 * k, 2.2 * k, c);
            bolt(ui, cx, cy + 1.5 * k, 7.4 * k, c);
        }
        "slam" => {
            ui.line(cx, cy - 8.5 * k, cx, cy + 1.0 * k, 3.2 * k, c);
            ui.line(cx - 5.5 * k, cy - 3.0 * k, cx, cy + 2.5 * k, 3.0 * k, c);
            ui.line(cx + 5.5 * k, cy - 3.0 * k, cx, cy + 2.5 * k, 3.0 * k, c);
            ui.line(cx - 9.0 * k, cy + 6.5 * k, cx + 9.0 * k, cy + 6.5 * k, 2.2 * k, c);
        }
        "charge" => {
            for i in 0..2 {
                let ox = (i as f32 - 0.5) * 7.0 * k;
                ui.line(cx + ox - 3.0 * k, cy - 7.0 * k, cx + ox + 4.0 * k, cy, 2.6 * k, c);
                ui.line(cx + ox - 3.0 * k, cy + 7.0 * k, cx + ox + 4.0 * k, cy, 2.6 * k, c);
            }
        }
        "skyfall" => {
            ui.diamond(cx, cy - 1.0 * k, 5.0 * k, 5.0 * k, c);
            ui.line(cx, cy - 10.0 * k, cx, cy - 4.5 * k, 2.2 * k, [1.0, 1.0, 1.0, 0.7 * alpha]);
            ui.line(cx - 6.5 * k, cy + 8.0 * k, cx + 6.5 * k, cy + 8.0 * k, 2.2 * k, c);
        }
        "titan" => {
            ui.tri([cx, cy - 9.5 * k], [cx + 9.0 * k, cy + 6.0 * k], [cx - 9.0 * k, cy + 6.0 * k], c);
            ui.line(cx, cy - 5.5 * k, cx + 3.0 * k, cy - 0.5 * k, 1.4 * k, dark);
            ui.line(cx, cy - 5.5 * k, cx - 3.0 * k, cy - 0.5 * k, 1.4 * k, dark);
            ui.line(cx - 9.0 * k, cy + 7.4 * k, cx + 9.0 * k, cy + 7.4 * k, 1.8 * k, [1.0, 1.0, 0.92, 0.85 * alpha]);
        }
        _ => {
            ui.diamond(cx, cy, 6.0 * k, 6.0 * k, c);
        }
    }
}

fn snowflake(ui: &mut UiBatch, cx: f32, cy: f32, len: f32, w: f32, col: [f32; 4]) {
    for k in 0..3 {
        let a = std::f32::consts::FRAC_PI_3 * k as f32 + 0.52;
        ui.line(cx - a.cos() * len, cy - a.sin() * len, cx + a.cos() * len, cy + a.sin() * len, w, col);
    }
}

fn bolt(ui: &mut UiBatch, cx: f32, cy: f32, k: f32, col: [f32; 4]) {
    // `k` is the bolt height; stroke widths stay proportional and thin.
    let w = k * 0.30;
    ui.line(cx + 0.30 * k, cy - k, cx - 0.44 * k, cy + 0.08 * k, w, col);
    ui.line(cx - 0.44 * k, cy + 0.08 * k, cx + 0.38 * k, cy + 0.08 * k, w * 0.92, col);
    ui.line(cx + 0.38 * k, cy + 0.08 * k, cx - 0.30 * k, cy + k, w, col);
}

/// Unique glyph for every element gem: fire, earth, frost, storm, strength.
fn elem_icon(ui: &mut UiBatch, cx: f32, cy: f32, s: f32, idx: usize, col: [f32; 3], alpha: f32) {
    let c = [col[0], col[1], col[2], alpha];
    let dark = [0.12, 0.08, 0.04, 0.85 * alpha];
    match idx {
        0 => {
            ui.circle(cx, cy + 3.0 * s, 5.2 * s, c, 12);
            ui.tri([cx, cy - 8.5 * s], [cx + 5.4 * s, cy + 3.0 * s], [cx - 4.0 * s, cy + 4.0 * s], c);
            ui.tri([cx, cy - 8.5 * s], [cx - 5.4 * s, cy + 3.0 * s], [cx - 1.0 * s, cy + 4.5 * s], c);
            ui.tri([cx + 0.4 * s, cy - 0.5 * s], [cx + 2.8 * s, cy + 5.0 * s], [cx - 2.6 * s, cy + 5.0 * s], [1.0, 0.94, 0.72, 0.92 * alpha]);
        }
        1 => {
            ui.tri([cx, cy - 8.5 * s], [cx + 9.0 * s, cy + 6.5 * s], [cx - 9.0 * s, cy + 6.5 * s], c);
            ui.tri([cx, cy - 8.5 * s], [cx + 3.2 * s, cy - 1.5 * s], [cx - 3.2 * s, cy - 1.5 * s], [1.0, 1.0, 0.94, 0.88 * alpha]);
            ui.line(cx - 9.0 * s, cy + 7.2 * s, cx + 9.0 * s, cy + 7.2 * s, 1.8 * s, dark);
        }
        2 => snowflake(ui, cx, cy, 8.6 * s, 2.0 * s, c),
        3 => bolt(ui, cx, cy + 0.5 * s, 8.0 * s, c),
        _ => {
            ui.diamond(cx, cy, 7.8 * s, 8.8 * s, c);
            ui.diamond(cx, cy, 4.8 * s, 5.8 * s, [0.16, 0.11, 0.05, 0.86 * alpha]);
            ui.line(cx - 3.0 * s, cy, cx + 3.0 * s, cy, 1.8 * s, c);
            ui.line(cx, cy - 3.4 * s, cx, cy + 3.4 * s, 1.8 * s, c);
        }
    }
}

fn draw_minimap(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);
    let (x, y, size) = ui::minimap_rect(w, h);
    let _ = h;
    let inset = 5.0 * s;
    let inner = size - inset * 2.0;
    ui.panel(x, y, size, size, 12.0 * s);
    let n = Game::minimap_grid_size();
    let cell = inner / n as f32;
    for j in 0..n {
        for i in 0..n {
            let c = g.mini_cols[j * n + i];
            ui.rect(x + inset + i as f32 * cell, y + inset + j as f32 * cell, cell + 0.35, cell + 0.35, c);
        }
    }
    // Dashed ring style inset and a soft vignette frame.
    ui.rect_outline(x + inset, y + inset, inner, inner, 1.3 * s, rgba(0x0A1224, 0.55));

    let p = &g.player;
    let span = g.mini_span;
    let scale = inner / span;
    let cx = x + inset + inner * 0.5;
    let cy = y + inset + inner * 0.5;
    let to_map = |wx: f32, wz: f32| -> (f32, f32, bool) {
        let dx = (wx - p.pos.x) * scale;
        let dz = (wz - p.pos.z) * scale;
        let mx = cx + dx;
        let my = cy + dz;
        let inside = mx > x + inset + 2.0 * s && mx < x + size - inset - 2.0 * s && my > y + inset + 2.0 * s && my < y + size - inset - 2.0 * s;
        (mx, my, inside)
    };
    // waystones
    for st in world::sites_near(p.pos.x, p.pos.z, 80.0) {
        let (mx, my, inside) = to_map(st.pad_x, st.pad_z);
        if inside {
            ui.diamond(mx, my, 3.4 * s, 3.4 * s, [0.55, 1.0, 0.95, 0.95]);
            ui.diamond(mx, my, 1.5 * s, 1.5 * s, [1.0, 1.0, 1.0, 1.0]);
        }
    }
    // elder
    let (ex, ey, ein) = to_map(g.elder.x, g.elder.y);
    if ein {
        ui.diamond(ex, ey, 3.2 * s, 3.2 * s, [1.0, 0.86, 0.42, 1.0]);
    }
    // enemies
    for e in &g.enemies {
        if !e.alive {
            continue;
        }
        let (mx, my, inside) = to_map(e.pos.x, e.pos.z);
        if inside {
            let rr = match e.kind {
                game::EKind::Brute => 3.0 * s,
                game::EKind::Shaman => 2.7 * s,
                game::EKind::Wisp => 2.2 * s,
                game::EKind::Raider => 2.5 * s,
            };
            ui.circle(mx, my, rr, if e.chasing { [1.0, 0.28, 0.28, 1.0] } else { [1.0, 0.48, 0.36, 0.9] }, 8);
            ui.circle(mx, my, rr * 0.42, [1.0, 0.88, 0.82, 0.9], 6);
        }
    }
    // wild mobs as small colored dots
    for m in &g.mobs {
        if !m.alive {
            continue;
        }
        let (mx, my, inside) = to_map(m.pos.x, m.pos.z);
        if inside {
            let c = m.sp().c1;
            ui.circle(mx, my, 1.9 * s, [c[0], c[1], c[2], 0.9], 6);
        }
    }
    // colossi as large markers
    for c in &g.colossi {
        let (mx, my, inside) = to_map(c.pos.x, c.pos.z);
        if inside {
            let rr = if c.def.is_levi() { 5.2 * s } else { 4.4 * s };
            let col = match c.def.typ {
                crate::colossi::TITAN => [0.84, 0.80, 0.72, 0.95],
                crate::colossi::STAG => [0.62, 1.0, 0.95, 0.95],
                _ => [0.42, 0.68, 1.0, 0.95],
            };
            ui.diamond(mx, my, rr, rr, col);
            ui.diamond(mx, my, rr * 0.42, rr * 0.42, [1.0, 1.0, 1.0, 0.9]);
        }
    }
    // player arrow (north-up map; camera rotation is not applied)
    let fx = p.yaw.sin();
    let fz = p.yaw.cos();
    let rx = p.yaw.cos();
    let rz = -p.yaw.sin();
    let tip = [cx + fx * 5.4 * s, cy + fz * 5.4 * s];
    let l = [cx - fx * 3.2 * s - rx * 3.3 * s, cy - fz * 3.2 * s - rz * 3.3 * s];
    let r = [cx - fx * 3.2 * s + rx * 3.3 * s, cy - fz * 3.2 * s + rz * 3.3 * s];
    ui.tri([tip[0] + 1.0, tip[1] + 1.0], [l[0] + 1.0, l[1] + 1.0], [r[0] + 1.0, r[1] + 1.0], rgba(0x000000, 0.55));
    ui.tri(tip, l, r, [1.0, 0.95, 0.78, 1.0]);
    ui.text(x + inset + 4.0 * s, y + inset + 3.0 * s, 6.8 * s, white_a(0.85), "N");
    ui.text(x + inset + 4.0 * s, y + size - inset - 10.0 * s, 6.4 * s, white_a(0.55), "MAP");
}

fn draw_dialogue(g: &Game, ui: &mut UiBatch) {
    let (w, h) = (g.w, g.h);
    let s = ui::ui_scale(w, h);
    ui.rect(0.0, 0.0, w, h, rgba(0x120C06, 0.55));
    let r = ui::dialogue_rects(w, h);
    ui.panel(r.x, r.y, r.w, r.h, 16.0 * s);

    // Portrait: 56 px rounded square tile (HTML #cport) with the hooded elder.
    let tx = r.x + 12.0 * s;
    let ty = r.y + 12.0 * s;
    let ts = 56.0 * s;
    ui.rounded_rect(tx, ty, ts, ts, 12.0 * s, rgba(0xFFECBE, 0.34));
    ui.rounded_rect(tx + 1.2 * s, ty + 1.2 * s, ts - 2.4 * s, ts - 2.4 * s, 11.0 * s, rgba(0x241C34, 1.0));
    ui.rounded_rect(tx + 1.2 * s, ty + 1.2 * s, ts - 2.4 * s, (ts - 2.4 * s) * 0.45, 11.0 * s, rgba(0xFFE0A0, 0.07));
    let px = tx + ts * 0.5;
    let py = ty + ts * 0.54;
    let pr = ts * 0.40;
    // hood
    ui.diamond(px, py - pr * 0.30, pr * 0.86, pr * 0.80, rgba(0x5A4E8A, 1.0));
    // face and beard
    ui.circle(px, py - pr * 0.06, pr * 0.46, rgba(0xE2B68C, 1.0), 16);
    ui.diamond(px, py + pr * 0.44, pr * 0.42, pr * 0.56, rgba(0xE8E4DE, 1.0));
    // eyes
    ui.circle(px - pr * 0.17, py - pr * 0.10, 1.2 * s, rgba(0x1B1A25, 1.0), 6);
    ui.circle(px + pr * 0.17, py - pr * 0.10, 1.2 * s, rgba(0x1B1A25, 1.0), 6);

    // Name, role and divider (HTML #cname / #crole).
    let nx = tx + ts + 12.0 * s;
    ui.text_bold(nx, r.y + 14.0 * s, 14.0 * s, GOLD, &g.dialogue_title());
    ui.text(nx, r.y + 34.0 * s, 8.4 * s, MUTED, &g.dialogue_role());
    ui.rect(nx, r.y + 50.0 * s, r.close.x - 10.0 * s - nx, 1.2, rgba(0xFFECBE, 0.22));

    // Close button: `.gb` square.
    ui.glass_button(&r.close, 12.0 * s, false);
    let ccx = r.close.cx();
    let ccy = r.close.cy();
    ui.line(ccx - 4.5 * s, ccy - 4.5 * s, ccx + 4.5 * s, ccy + 4.5 * s, 2.0 * s, TX);
    ui.line(ccx + 4.5 * s, ccy - 4.5 * s, ccx - 4.5 * s, ccy + 4.5 * s, 2.0 * s, TX);

    let text = g.dialogue_text();
    ui.wrapped(r.x + 14.0 * s, r.y + 78.0 * s, 10.4 * s, TX, &text, r.w - 28.0 * s, 15.0 * s);

    let labels = g.dialogue_button_labels();
    ui.gold_button(&r.a, 11.0 * s);
    ui.text_centered_shadow(r.a.cx(), r.a.cy() - 5.2 * s, 9.6 * s, DARK, &labels.0, true);
    ui.glass_button(&r.b, 11.0 * s, false);
    ui.text_centered(r.b.cx(), r.b.cy() - 5.2 * s, 9.6 * s, TX, &labels.1);

    let _ = (clamp(0.0, 0.0, 1.0), V3::ZERO);
}
