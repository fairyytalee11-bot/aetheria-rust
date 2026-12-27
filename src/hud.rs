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
    // Vertical gradient: zenith to horizon, then soft haze down to the ground.
    let top = [pal.top[0], pal.top[1], pal.top[2], 1.0];
    let hor = [pal.horizon[0], pal.horizon[1], pal.horizon[2], 1.0];
    let fog = [pal.fog[0], pal.fog[1], pal.fog[2], 1.0];
    ui.gradient_rect(0.0, 0.0, w, mid, top, hor);
    ui.gradient_rect(0.0, mid, w, h - mid, hor, fog);

    // Sun and moon follow the same time-of-day angle as the world light.
    let ang = (g.time_of_day.rem_euclid(1.0) - 0.25) * std::f32::consts::TAU;
    let (sy, sx) = ang.sin_cos();
    let sun_x = w * (0.5 + sx * 0.40);
    let sun_y = mid * (1.02 - sy.max(-0.2) * 0.86);

    // Stars at night.
    if pal.star_alpha > 0.02 {
        for i in 0..110 {
            let fx = ((i * 73 + 19) % 997) as f32 / 997.0;
            let fy = ((i * 131 + 47) % 991) as f32 / 991.0;
            let x = fx * w;
            let y = fy * mid * 0.88;
            let tw = 0.62 + 0.38 * (g.time * (0.8 + (i % 7) as f32 * 0.17) + i as f32).sin().abs();
            let sz = if i % 9 == 0 { 2.4 } else if i % 3 == 0 { 1.7 } else { 1.15 };
            ui.rect(x, y, sz, sz, [0.88, 0.93, 1.0, pal.star_alpha * tw]);
        }
    }

    // Wide warm bloom around the sun near the horizon.
    if sy > -0.30 {
        let glow = clamp(sy.max(0.0) + 0.25, 0.0, 1.0);
        let sc = pal.sun_color;
        let gr = 0.25 + 0.75 * pal.star_alpha.min(1.0);
        let _ = gr;
        for (rx, ry, a) in [(0.62f32, 0.20f32, 0.10f32), (0.42, 0.13, 0.14), (0.26, 0.085, 0.20)] {
            ui.ellipse(sun_x, sun_y, w * rx, h * ry, [sc[0] * 0.9 + 0.10, sc[1] * 0.75 + 0.14, sc[2] * 0.62 + 0.16, a * glow], 28);
        }
    }

    // Soft painted cloud banks that drift slowly across the sky.
    let dark_sky = pal.star_alpha > 0.35;
    let cloud_col = if dark_sky {
        [0.46, 0.52, 0.70]
    } else {
        [lerp_sky(pal.horizon[0], 1.0, 0.55), lerp_sky(pal.horizon[1], 1.0, 0.45), lerp_sky(pal.horizon[2], 1.0, 0.42)]
    };
    let drift = g.time * 0.0032 + g.time_of_day * 0.7;
    for c in 0..8 {
        let fi = c as f32;
        let fx = (fi * 0.173 + 0.07 + drift * (0.6 + (c % 3) as f32 * 0.25)).rem_euclid(1.0);
        let cx = fx * w * 1.2 - w * 0.1;
        let cy = mid * (0.14 + (c % 4) as f32 * 0.115) + (fi * 1.7).sin() * mid * 0.02;
        let cw = w * (0.10 + (c % 3) as f32 * 0.045);
        let ch = h * (0.014 + (c % 2) as f32 * 0.007);
        let a = if dark_sky { 0.09 } else { 0.19 };
        ui.ellipse(cx, cy, cw, ch, [cloud_col[0], cloud_col[1], cloud_col[2], a], 22);
        ui.ellipse(cx - cw * 0.38, cy + ch * 0.55, cw * 0.62, ch * 0.8, [cloud_col[0], cloud_col[1], cloud_col[2], a * 0.8], 18);
        ui.ellipse(cx + cw * 0.42, cy + ch * 0.40, cw * 0.55, ch * 0.7, [cloud_col[0], cloud_col[1], cloud_col[2], a * 0.75], 18);
        ui.ellipse(cx + cw * 0.10, cy - ch * 0.45, cw * 0.45, ch * 0.75, [cloud_col[0], cloud_col[1], cloud_col[2], a * 0.65], 16);
    }

    if sy > -0.10 {
        let x = sun_x;
        let y = sun_y;
        let r = (15.0 + 9.0 * (1.0 - sy.max(0.0))) * s;
        let sc = pal.sun_color;
        ui.circle(x, y, r * 4.2, [sc[0], sc[1] * 0.85, sc[2] * 0.62, 0.07], 28);
        ui.circle(x, y, r * 2.6, [sc[0], sc[1] * 0.85, sc[2] * 0.62, 0.12], 24);
        ui.circle(x, y, r * 1.7, [sc[0], sc[1] * 0.88, sc[2] * 0.66, 0.18], 22);
        ui.circle(x, y, r, [1.0, 0.94, 0.78, 0.96], 24);
    }
    if sy < 0.10 {
        let x = w * (0.5 - sx * 0.34);
        let y = mid * (1.02 + sy * 0.86);
        let r = 13.0 * s;
        ui.circle(x, y, r * 2.2, [0.70, 0.80, 1.0, 0.08], 20);
        ui.circle(x, y, r, [0.90, 0.94, 1.0, 0.92], 24);
        ui.circle(x + r * 0.38, y - r * 0.22, r * 0.84, [pal.top[0] * 0.7 + 0.04, pal.top[1] * 0.7 + 0.05, pal.top[2] * 0.7 + 0.10, 1.0], 20);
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
    let tsize = (52.0 * s).min(w * 0.09).min(h * 0.155);
    let ty = (h * 0.05).max(10.0 * s);
    let cx = w * 0.5;
    // faint glow layers
    for (dx, dy, a) in [(0.0, 2.5 * s, 0.20), (-1.5 * s, 0.0, 0.10), (1.5 * s, 0.0, 0.10)] {
        let col = [1.0, 0.72, 0.30, a];
        let maxc = tx("AETHERIA", tsize);
        let _ = maxc;
        ui.text_centered(cx + dx, ty + dy, tsize, col, "AETHERIA");
    }
    ui.text_centered_shadow(cx, ty, tsize, [1.0, 0.92, 0.70, 1.0], "AETHERIA", true);
    // Thin accent strokes.
    let after = ty + tsize + 7.0 * s;
    ui.rect(cx - 86.0 * s, after, 58.0 * s, 1.5, rgba(0xF0C86E, 0.7));
    ui.rect(cx + 28.0 * s, after, 58.0 * s, 1.5, rgba(0xF0C86E, 0.7));
    ui.diamond(cx, after + 0.75, 5.0 * s, 5.0 * s, GOLD);
    ui.text_centered(cx, after + 12.0 * s, 9.0 * s, white_a(0.88), "AN OPEN-WORLD ACTION ADVENTURE");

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
    ui.text_centered_shadow(w * 0.5, top - 40.0 * s, 22.0 * s, [1.0, 0.89, 0.63, 1.0], "PAUSED", true);
    let sub = format!("LEVEL {}  -  {} KILLS  -  {} GOLD", g.player.lvl, g.player.kills, g.player.gold);
    ui.text_centered(w * 0.5, top - 16.0 * s, 8.4 * s, MUTED, &sub);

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
            Btn::Quit => {
                ui.glass_button(hit, r, false);
                ui.text_centered(hit.cx(), hit.cy() - 5.0 * s, 10.0 * s, TX, "SAVE AND QUIT TO TITLE");
            }
            _ => {}
        }
    }
    let last_bottom = hits.last().map(|x| x.y + x.h).unwrap_or(190.0 * s);
    let help_x = px + 16.0 * s;
    let help_y = last_bottom + 16.0 * s;
    ui.text(help_x, help_y, 8.2 * s, AUGHT, "HOW TO PLAY");
    let help = "MOVE: LEFT JOYSTICK.  LOOK: DRAG THE SCENE.\nATTACK: TAP OR HOLD FOR A FOUR-HIT COMBO.\nJUMP: ALSO RISES WHILE FLYING.\nDODGE: QUICK DASH WITH BRIEF PROTECTION.\nSKILL: TAP TO CAST THE SELECTED SKILL. HOLD TO CHARGE METEOR, BOULDER, GLACIER ORB AND THUNDER SPHERE, THEN RELEASE.\nNEXT SKILL: TAP TO CYCLE THE SKILLS OF YOUR ELEMENT.\nEACH SKILL HAS ITS OWN COOLDOWN. SUPER SKILLS UNLOCK AT LEVEL 8 AND COST 70 MP.\nFLY: TOGGLE FLIGHT. LOOK UP OR DOWN TO CLIMB OR DIVE.\nSPRINT: TOGGLE FAST MOVEMENT.\nELEMENT: TAP TO SWITCH FIRE, EARTH, FROST, STORM AND STRENGTH.\nPOTION: TAP THE POTION CHIP IN THE TOP-LEFT PANEL.\nWAYSTONES: STAND NEAR A BEACON AND TAP THE PROMPT TO REST AND SAVE.\nELDER MAREN: TALK AT DAWNREST FOR THE QUEST.";
    let bottom = ui.wrapped(help_x, help_y + 12.0 * s, 7.9 * s, white_a(0.84), help, pw - 32.0 * s, 11.0 * s);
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

    // ---- top-right controls (HTML #ctrls .gb): TIME, SOUND, MENU ----
    for hit in ui::game_buttons(w, h) {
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
        let ty = 12.0 * s;
        ui.panel(tx - 10.0 * s, ty, tw + 20.0 * s, 42.0 * s, 16.0 * s);
        ui.text_centered_shadow(w * 0.5, ty + 6.0 * s, 8.2 * s, [1.0, 0.86, 0.80, 1.0], &format!("{}  LV {}", e.kind.name(), e.lvl), false);
        ui.bar(tx, ty + 21.0 * s, tw, 12.0 * s, e.hp / e.max_hp, rgba(0xFF4F6A, 1.0), rgba(0xFF9AA8, 1.0));
        ui.text_centered(tx + tw * 0.5, ty + 23.4 * s, 7.2 * s, [1.0, 1.0, 1.0, 0.95], &format!("{:.0}/{:.0}", e.hp.ceil(), e.max_hp));
    }

    // ---- action orbs and pills (HTML #acts / #acts2) ----
    let elem = game::ELEMENTS[p.el];
    for hit in ui::game_buttons(w, h) {
        let r = hit.r();
        let cx = hit.cx();
        let cy = hit.cy();
        match hit.btn {
            Btn::Pause | Btn::Time | Btn::Sound => {}
            Btn::Attack => {
                let hold = g.is_button_held(Btn::Attack);
                let (inner, outer) = if hold {
                    (rgba(0xFFF0B0, 0.96), rgba(0xC97A1E, 0.94))
                } else {
                    (rgba(0xFFD486, 0.90), rgba(0x9A4A12, 0.90))
                };
                ab_orb(ui, &hit, s, inner, outer, [1.0, 0.62, 0.22, if hold { 0.42 } else { 0.20 }]);
                // crossed blades
                let oy = -3.0 * s;
                ui.line(cx - 12.0 * s, cy - 15.0 * s + oy, cx + 12.0 * s, cy + 3.0 * s + oy, 2.6 * s, [1.0, 0.98, 0.88, 0.95]);
                ui.line(cx + 12.0 * s, cy - 15.0 * s + oy, cx - 12.0 * s, cy + 3.0 * s + oy, 2.6 * s, [1.0, 0.98, 0.88, 0.95]);
                ui.line(cx - 12.0 * s, cy - 4.0 * s + oy, cx - 16.0 * s, cy + 1.0 * s + oy, 2.6 * s, [0.35, 0.22, 0.12, 0.95]);
                ui.line(cx + 12.0 * s, cy - 4.0 * s + oy, cx + 16.0 * s, cy + 1.0 * s + oy, 2.6 * s, [0.35, 0.22, 0.12, 0.95]);
                ui.text_centered_shadow(cx, cy + 14.0 * s, 8.8 * s, [1.0, 0.98, 0.90, 1.0], "ATTACK", true);
            }
            Btn::Jump => {
                let hold = g.is_button_held(Btn::Jump);
                if hold {
                    ab_orb(ui, &hit, s, rgba(0xFFECB0, 0.90), rgba(0xC98A2C, 0.90), [1.0, 0.72, 0.30, 0.30]);
                } else {
                    ab_orb(ui, &hit, s, rgba(0xFFF4D2, 0.30), rgba(0x241C14, 0.72), [0.0, 0.0, 0.0, 0.0]);
                }
                let fg = if hold { DARK } else { TX };
                ui.text_centered(cx, cy - 10.0 * s, 8.6 * s, fg, "JUMP");
                ui.text_centered(cx, cy + 2.0 * s, 6.4 * s, if hold { DARK } else if p.fly { GOLD } else { MUTED }, if p.fly { "RISE" } else { "HOP" });
            }
            Btn::Dodge => {
                ab_orb(ui, &hit, s, rgba(0xFFF4D2, 0.30), rgba(0x241C14, 0.72), [0.70, 0.92, 1.0, 0.16]);
                ui.text_centered(cx, cy - 11.0 * s, 8.0 * s, TX, "DODGE");
                if p.dodge_cd > 0.0 {
                    let frac = (p.dodge_cd / 0.85).clamp(0.0, 1.0);
                    ui.arc(cx, cy, r - 2.5 * s, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (1.0 - frac), 2.5 * s, rgba(0x9FDFFF, 0.85), 28);
                    ui.text_centered(cx, cy + 2.0 * s, 7.4 * s, MUTED, "WAIT");
                } else {
                    ui.text_centered(cx, cy + 2.0 * s, 6.2 * s, MUTED, "DASH");
                }
            }
            Btn::Skill => {
                let sk = g.selected_skill();
                let slot = g.selected_slot();
                let cd = p.sk_cd[slot];
                let cd_max = p.sk_cd_max[slot];
                let locked = sk.super_skill && p.lvl < 8;
                let can = p.mp >= sk.mp && cd <= 0.0 && !locked;
                let alpha = if can { 1.0 } else { 0.55 };
                let c = elem.color;
                let charging = g.charge.filter(|(e, _, _)| *e == p.el);
                let inner = [c[0] * 0.45 + 0.55, c[1] * 0.45 + 0.55, c[2] * 0.45 + 0.55, 0.92 * alpha];
                let outer = [c[0] * 0.42, c[1] * 0.42, c[2] * 0.42, 0.88 * alpha];
                ab_orb(ui, &hit, s, inner, outer, [c[0], c[1], c[2], if can { 0.34 } else { 0.12 }]);
                if sk.super_skill {
                    ui.circle(cx, cy, r - 3.0 * s, rgba(0x3A2210, 0.55), 26);
                }
                let tiny = if locked { "LOCKED".to_string() } else { format!("{} MP", sk.mp as i32) };
                let bottom = if locked { "LV 8" } else if sk.super_skill { "SUPER" } else if sk.charge { "HOLD" } else { "SKILL" };
                ui.text_centered(cx, cy - 16.0 * s, 5.8 * s, [c[0] * 0.65 + 0.35, c[1] * 0.65 + 0.35, c[2] * 0.65 + 0.35, alpha], sk.name);
                ui.text_centered_shadow(cx, cy - 4.0 * s, 9.0 * s, if sk.super_skill { [1.0, 0.92, 0.66, 1.0] } else { white_a(alpha) }, bottom, true);
                ui.text_centered(cx, cy + 8.0 * s, 6.4 * s, MUTED, &tiny);
                if let Some((_, _, t)) = charging {
                    let frac = (t / 1.15).clamp(0.0, 1.0);
                    ui.arc(cx, cy, r - 1.0 * s, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac, 3.2 * s, [1.0, 0.95, 0.72, 0.95], 30);
                    ui.text_centered(cx, cy + 18.5 * s, 6.0 * s, GOLD, "RELEASE");
                } else if cd > 0.0 {
                    let frac = (cd / cd_max.max(0.1)).clamp(0.0, 1.0);
                    ui.arc(cx, cy, r - 2.2 * s, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac, 3.0 * s, rgba(0xFFFFFF, 0.75), 30);
                    ui.circle(cx, cy, r - 4.0 * s, rgba(0x120C06, 0.52), 26);
                    ui.text_centered(cx, cy - 5.0 * s, 11.5 * s, TX, &format!("{:.1}", cd));
                }
            }
            Btn::SkillCycle => {
                let c = elem.color;
                let inner = [c[0] * 0.45 + 0.55, c[1] * 0.45 + 0.55, c[2] * 0.45 + 0.55, 0.90];
                let outer = [c[0] * 0.40, c[1] * 0.40, c[2] * 0.40, 0.86];
                ab_orb(ui, &hit, s, inner, outer, [c[0], c[1], c[2], 0.22]);
                ui.text_centered(cx, cy - 9.5 * s, 7.4 * s, [c[0] * 0.65 + 0.35, c[1] * 0.65 + 0.35, c[2] * 0.65 + 0.35, 1.0], elem.name);
                ui.text_centered(cx, cy + 2.0 * s, 6.0 * s, MUTED, "SWITCH");
            }
            Btn::Element => {
                let c = elem.color;
                let inner = [c[0] * 0.45 + 0.55, c[1] * 0.45 + 0.55, c[2] * 0.45 + 0.55, 0.90];
                let outer = [c[0] * 0.40, c[1] * 0.40, c[2] * 0.40, 0.86];
                ab_orb(ui, &hit, s, inner, outer, [c[0], c[1], c[2], 0.22]);
                ui.text_centered(cx, cy - 9.0 * s, 7.0 * s, [c[0] * 0.65 + 0.35, c[1] * 0.65 + 0.35, c[2] * 0.65 + 0.35, 1.0], elem.name);
                ui.text_centered(cx, cy + 2.5 * s, 6.0 * s, MUTED, "ELEMENT");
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
        ui.ring(jx, jy, jr, jr - 1.4 * s, rgba(0xFFECBE, 0.30), 36);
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
            ui.text_centered_shadow(w * 0.5, hit.y + 13.6 * s, 9.8 * s, [1.0, 0.92, 0.70, 1.0], label, true);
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

    // ---- toasts (HTML #toasts): glass pills at 66 px from the top ----
    let mut ty = 66.0 * s;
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
