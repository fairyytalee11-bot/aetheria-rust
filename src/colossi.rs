//! Colossi: the giant roamers from the HTML (Stone Titan, Spirit Stag, Sky Leviathan).
//! Definitions and poses follow the HTML COLOSSI_DEF / colossusDefsNear / colossusPose code.

use crate::math::{clamp, damp, damp_ang, V3};
use crate::world;

pub const TITAN: u8 = 0;
pub const STAG: u8 = 1;
pub const LEVI: u8 = 2;

pub const CCELL: f32 = 3400.0;

pub const ST_WALK: u8 = 0;
pub const ST_REST: u8 = 1;

#[derive(Clone, Debug)]
pub struct Def {
    pub key: u64,
    pub typ: u8,
    pub ax: f32,
    pub az: f32,
    pub r: f32,
    pub spd: f32,
    pub alt: f32,
    pub ph: f32,
    pub name: &'static str,
}

impl Def {
    pub fn is_levi(&self) -> bool {
        self.typ == LEVI
    }
    pub fn spawn_range(&self) -> f32 {
        if self.is_levi() {
            2600.0
        } else {
            1100.0
        }
    }
    pub fn keep_range(&self) -> f32 {
        if self.is_levi() {
            3400.0
        } else {
            1600.0
        }
    }
    pub fn name(&self) -> &'static str {
        self.name
    }
}

fn mk(key: u64, typ: u8, ax: f32, az: f32, r: f32, spd: f32, alt: f32) -> Def {
    let ph = world::hash2(ax as i32, az as i32, 77) * std::f32::consts::TAU;
    let name = match typ {
        TITAN => "Stone Titan",
        STAG => "Spirit Stag",
        _ => "Sky Leviathan",
    };
    Def {
        key,
        typ,
        ax,
        az,
        r,
        spd,
        alt,
        ph,
        name,
    }
}

/// The fixed three colossi plus the random ones of the 3400 m cells around a point.
pub fn defs_near(x: f32, z: f32) -> Vec<Def> {
    let mut out = vec![
        mk(1, TITAN, 380.0, -430.0, 150.0, 2.4, 0.0),
        mk(2, STAG, -260.0, 380.0, 90.0, 3.2, 0.0),
        mk(3, LEVI, 260.0, -980.0, 650.0, 34.0, 300.0),
    ];
    let ci = (x / CCELL).floor() as i32;
    let cj = (z / CCELL).floor() as i32;
    for a in ci - 1..=ci + 1 {
        for b in cj - 1..=cj + 1 {
            let h = world::hash2(a, b, 4242);
            if h >= 0.55 {
                continue;
            }
            let typ = if h < 0.18 {
                TITAN
            } else if h < 0.36 {
                STAG
            } else {
                LEVI
            };
            let ax = (a as f32 + 0.2 + world::hash2(a, b, 1) * 0.6) * CCELL;
            let az = (b as f32 + 0.2 + world::hash2(a, b, 2) * 0.6) * CCELL;
            let mut r = 120.0 + world::hash2(a, b, 3) * 500.0;
            let mut spd = 3.0;
            let mut alt = 0.0;
            if typ == LEVI {
                spd = 32.0;
                alt = 260.0 + world::hash2(a, b, 5) * 150.0;
                r = 500.0 + world::hash2(a, b, 6) * 300.0;
            } else if typ == STAG {
                r = 100.0 + world::hash2(a, b, 7) * 80.0;
            }
            let key = 0x4000_0000_0000_0000u64 | ((a as u32 as u64) << 32) | (b as u32 as u64);
            out.push(mk(key, typ, ax, az, r, spd, alt));
        }
    }
    out
}

pub fn t0_of(d: &Def) -> f32 {
    world::hash2(d.ax as i32, d.az as i32, 9) * 500.0
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub a: f32,
}

/// Where a colossus is along its orbit at time `t`, from the HTML colossusPose function.
pub fn pose(d: &Def, t: f32) -> Pose {
    let w = d.spd / d.r.max(0.1);
    let a = d.ph + t * w * if d.is_levi() { 1.0 } else { 0.5 };
    let (sa, ca) = a.sin_cos();
    let k = if d.is_levi() { 0.7 } else { 1.0 };
    let x = d.ax + ca * d.r;
    let z = d.az + sa * d.r * k;
    let dx = -sa;
    let dz = ca * k;
    let y = if d.is_levi() {
        d.alt + (a * 2.3).sin() * 60.0
    } else {
        world::height_at(x, z)
    };
    Pose {
        x,
        y,
        z,
        yaw: dx.atan2(dz),
        a,
    }
}

/// A live colossus: its def plus animation state.
#[derive(Clone, Debug)]
pub struct Colossus {
    pub def: Def,
    pub pos: V3,
    pub t0: f32,
    pub cool: f32,
    pub state: u8,
    pub state_t: f32,
    pub greet_t: f32,
    pub phase: f32,
    pub walk_t: f32,
    pub speed_k: f32,
    pub gk: f32,
    pub last_foot: i32,
    pub dist: f32,
    pub yaw: f32,
    pub roll: f32,
    pub r: f32,
}

impl Colossus {
    pub fn new(def: Def) -> Self {
        let t0 = t0_of(&def);
        Self {
            def,
            pos: V3::ZERO,
            t0,
            cool: 0.0,
            state: ST_WALK,
            state_t: 0.0,
            greet_t: 0.0,
            phase: 0.0,
            walk_t: 0.0,
            speed_k: 1.0,
            gk: 0.0,
            last_foot: 0,
            dist: 1.0e9,
            yaw: 0.0,
            roll: 0.0,
            r: 0.0,
        }
    }
    pub fn name(&self) -> &'static str {
        self.def.name()
    }
}

/// Events from one colossus step, for the game camera and particles.
#[derive(Clone, Copy, Default)]
pub struct Fx {
    pub shake: f32,
    pub roar: Option<f32>,
    pub dust: Option<(V3, f32)>,
}

/// Step one colossus for `dt` seconds. `t` is the game run time.
pub fn step(c: &mut Colossus, t: f32, dt: f32, px: f32, py: f32, pz: f32, rnd: &mut dyn FnMut() -> f32) -> Fx {
    let mut fx = Fx::default();
    let g = t + c.t0;
    c.state_t -= dt;
    match c.def.typ {
        LEVI => {
            let p = pose(&c.def, g);
            c.pos = V3::new(p.x, p.y, p.z);
            c.yaw = p.yaw;
            c.roll = (g * 0.4).sin() * 0.25;
            c.dist = ((px - p.x).powi(2) + (pz - p.z).powi(2) + (py - p.y).powi(2)).sqrt();
            c.cool -= dt;
            if c.dist < 900.0 && c.cool <= 0.0 {
                c.cool = 22.0 + rnd() * 15.0;
                fx.roar = Some(clamp(1.0 - c.dist / 900.0, 0.1, 1.0));
                fx.shake = clamp(1.0 - c.dist / 500.0, 0.0, 0.4);
            }
            c.r = 80.0;
        }
        TITAN => {
            if c.state_t <= 0.0 {
                c.state = if c.state == ST_WALK && rnd() < 0.4 { ST_REST } else { ST_WALK };
                c.state_t = 8.0 + rnd() * 10.0;
            }
            let walking = c.state == ST_WALK && c.greet_t <= 0.0;
            c.greet_t = (c.greet_t - dt).max(0.0);
            c.speed_k = damp(c.speed_k, if walking { 1.0 } else { 0.0 }, 1.5, dt);
            c.walk_t = if c.walk_t == 0.0 { g } else { c.walk_t } + dt * c.speed_k;
            let wp = pose(&c.def, c.walk_t);
            c.pos = V3::new(wp.x, wp.y, wp.z);
            c.yaw = wp.yaw;
            c.phase += dt * 1.4 * c.speed_k;
            let ph = c.phase;
            let s = ph.sin();
            let cs = ph.cos();
            let k = c.speed_k;
            let foot = if s >= 0.0 { 1 } else { -1 };
            if foot != c.last_foot && k > 0.5 {
                c.last_foot = foot;
                let dist = ((px - c.pos.x).powi(2) + (pz - c.pos.z).powi(2)).sqrt();
                let v = clamp(1.0 - dist / 400.0, 0.0, 1.0);
                if v > 0.02 {
                    fx.shake = v * 0.3;
                }
                if dist < 260.0 {
                    let f = foot as f32;
                    let fx_ = c.pos.x + c.yaw.cos() * f * 5.0;
                    let fz_ = c.pos.z - c.yaw.sin() * f * 5.0;
                    fx.dust = Some((V3::new(fx_, c.pos.y + 0.4, fz_), v.max(0.25)));
                }
            }
            c.r = 24.0;
        }
        _ => {
            if c.state_t <= 0.0 {
                c.state = if c.state == ST_WALK && rnd() < 0.6 { ST_REST } else { ST_WALK };
                c.state_t = 6.0 + rnd() * 8.0;
            }
            let dist = ((px - c.pos.x).powi(2) + (pz - c.pos.z).powi(2)).sqrt();
            let near = dist < 40.0;
            let walking = c.state == ST_WALK && !near;
            c.speed_k = damp(c.speed_k, if walking { 1.0 } else { 0.0 }, 2.0, dt);
            c.walk_t = if c.walk_t == 0.0 { g } else { c.walk_t } + dt * c.speed_k;
            let wp = pose(&c.def, c.walk_t);
            c.pos = V3::new(wp.x, wp.y, wp.z);
            c.phase += dt * 2.4 * c.speed_k;
            if near {
                let ty = (px - c.pos.x).atan2(pz - c.pos.z);
                c.yaw = damp_ang(c.yaw, ty, 1.5, dt);
            } else {
                c.yaw = damp_ang(c.yaw, wp.yaw, 2.0, dt);
            }
            let graze = if c.state == ST_REST && !near { 1.0 } else { 0.0 };
            c.gk = damp(c.gk, graze, 2.0, dt);
            c.r = 14.0;
        }
    }
    c.dist = ((px - c.pos.x).powi(2) + (pz - c.pos.z).powi(2)).sqrt();
    fx
}
