//! Procedural world: the original game's noise, heightfield, biomes and sites,
//! plus native chunk meshes for terrain, forests, settlements and sky islands.

use crate::math::{clamp, lerp, rgb, rgba, smoothstep, V3};
use crate::mesh::{MeshBuilder, MeshData, MAT_CRYSTAL, MAT_DETAIL, MAT_EMISSIVE, MAT_GRASS, MAT_LEAF, MAT_PLASTER, MAT_ROCK, MAT_ROOF, MAT_STONE, MAT_TERRAIN, MAT_WATERFALL, MAT_WOOD};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

pub const CHUNK: f32 = 64.0;
pub const REG: f32 = 720.0;
pub const WATER_Y: f32 = 0.0;
const CELLS: usize = 8;

static SEED: AtomicI32 = AtomicI32::new(0);
static WORLD_R_BITS: AtomicU32 = AtomicU32::new(0x7f800000); // +infinity
static ISLES_BITS: AtomicU32 = AtomicU32::new(0x3f1eb852); // 0.62, medium density
static GRASS_BITS: AtomicU32 = AtomicU32::new(0x3f400000); // 0.75, grass density

/// Grass density (0.1 to 1.0) used when a chunk is built.
pub fn set_grass_density(v: f32) {
    GRASS_BITS.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}
pub fn grass_density() -> f32 {
    f32::from_bits(GRASS_BITS.load(Ordering::Relaxed))
}

/// One terrain deformation (HTML `DEF` entry). Negative `h` is a crater, positive `h` a mound.
#[derive(Clone, Debug)]
pub struct Deform {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub h: f32,
    /// Surface mark: "fire", "earth", "frost", "storm", "doom" or "ether".
    pub t: &'static str,
    /// Island seed; 0 for the world terrain.
    pub s: i32,
}

/// Terrain deformations (craters and mounds) created by skills.
static DEFORMS: std::sync::Mutex<Vec<Deform>> = std::sync::Mutex::new(Vec::new());
/// Count of live deformations, so height lookups skip the lock when the land is untouched.
static DEF_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Bumped on every change so the renderer can rebuild the touched chunks.
static DEFORM_VER: AtomicU32 = AtomicU32::new(0);
const DEFMAX: usize = 140;

/// Surface mark colors from the HTML `MARKC` table.
fn mark_color(mark: &str) -> [f32; 3] {
    match mark {
        "ether" => [0.22, 0.80, 0.72],
        "doom" => [0.08, 0.04, 0.12],
        "fire" => [0.07, 0.05, 0.04],
        "earth" => [0.46, 0.33, 0.20],
        "frost" => [0.72, 0.90, 1.00],
        "storm" => [0.18, 0.14, 0.30],
        _ => [0.40, 0.30, 0.18],
    }
}

/// Version of the deformation list. Changes when a skill shapes the ground.
pub fn deform_ver() -> u32 {
    DEFORM_VER.load(Ordering::Relaxed)
}

/// HTML flying-island density: low, medium or high spawn chance.
pub fn set_isles(threshold: f32) {
    ISLES_BITS.store(threshold.to_bits(), Ordering::Relaxed);
}

pub fn isles_density() -> f32 {
    f32::from_bits(ISLES_BITS.load(Ordering::Relaxed))
}

pub fn set_world(seed: i32, world_r: f32) {
    SEED.store(seed, Ordering::Relaxed);
    WORLD_R_BITS.store(world_r.to_bits(), Ordering::Relaxed);
    REGIONS.with(|c| c.borrow_mut().clear());
}

pub fn current_seed() -> i32 {
    SEED.load(Ordering::Relaxed)
}

/// Replace the deformation list (used when loading a save).
pub fn set_deforms(defs: Vec<Deform>) {
    if let Ok(mut g) = DEFORMS.lock() {
        *g = defs;
        while g.len() > DEFMAX {
            g.remove(0);
        }
        DEF_COUNT.store(g.len(), Ordering::Relaxed);
    }
    DEFORM_VER.fetch_add(1, Ordering::Relaxed);
}

/// Snapshot of the current deformations for saving.
pub fn get_deforms() -> Vec<Deform> {
    DEFORMS.lock().map(|g| g.clone()).unwrap_or_default()
}

/// Add a crater (`height` < 0) or a mound (`height` > 0). Keeps the list small, like HTML DEFMAX.
pub fn add_deform(x: f32, z: f32, radius: f32, height: f32, mark: &'static str) {
    if !(x.is_finite() && z.is_finite() && radius > 0.0 && height.is_finite()) {
        return;
    }
    if let Ok(mut g) = DEFORMS.lock() {
        g.push(Deform { x, z, r: radius, h: height, t: mark, s: 0 });
        while g.len() > DEFMAX {
            g.remove(0);
        }
        DEF_COUNT.store(g.len(), Ordering::Relaxed);
    }
    DEFORM_VER.fetch_add(1, Ordering::Relaxed);
}

/// Height offset from all deformations at (x, z). Port of the HTML `deformAt`:
/// craters sink with a noise-driven bowl and a raised rim; mounds bulge softly.
pub fn deform_at(x: f32, z: f32) -> f32 {
    if DEF_COUNT.load(Ordering::Relaxed) == 0 {
        return 0.0;
    }
    let Ok(defs) = DEFORMS.lock() else { return 0.0 };
    let mut h = 0.0f32;
    for d in defs.iter() {
        if d.s != 0 {
            continue;
        }
        let dx = x - d.x;
        let dz = z - d.z;
        let q = (dx * dx + dz * dz).sqrt() / d.r;
        if q >= 1.4 {
            continue;
        }
        if d.h < 0.0 {
            if q < 1.0 {
                h += d.h * (1.0f32).min((1.0 - q * q) * 1.35) * (0.8 + 0.4 * vnoise(x * 0.22, z * 0.22, 31));
            }
            let rm = 1.0 - (q - 1.0).abs() / 0.4;
            if rm > 0.0 {
                h -= d.h * 0.3 * rm * rm * (0.7 + 0.6 * vnoise(x * 0.4, z * 0.4, 77));
            }
        } else if q < 1.0 {
            let k = 1.0 - q * q;
            h += d.h * k * k * (0.75 + 0.5 * vnoise(x * 0.35, z * 0.35, 78));
        }
    }
    h.clamp(-16.0, 18.0)
}

/// Strongest surface mark at (x, z): (element, weight 0..1) or None. Port of HTML `deformMark`.
pub fn deform_mark(x: f32, z: f32) -> Option<(&'static str, f32)> {
    if DEF_COUNT.load(Ordering::Relaxed) == 0 {
        return None;
    }
    let Ok(defs) = DEFORMS.lock() else { return None };
    let mut best: Option<&'static str> = None;
    let mut bw = 0.0f32;
    for d in defs.iter() {
        if d.s != 0 {
            continue;
        }
        let w = 1.0 - (x - d.x).hypot(z - d.z) / (d.r * 1.25);
        if w > bw {
            bw = w;
            best = Some(d.t);
        }
    }
    best.map(|t| (t, (bw * 2.2).clamp(0.0, 1.0)))
}

/// True when a deformation touches the 64 m chunk at (cx, cz).
pub fn chunk_deformed(cx: i32, cz: i32) -> bool {
    let Ok(defs) = DEFORMS.lock() else { return false };
    let x0 = cx as f32 * CHUNK;
    let z0 = cz as f32 * CHUNK;
    for d in defs.iter() {
        if d.s != 0 {
            continue;
        }
        let r = d.r * 1.4;
        if d.x + r > x0 && d.x - r < x0 + CHUNK && d.z + r > z0 && d.z - r < z0 + CHUNK {
            return true;
        }
    }
    false
}

pub fn world_r() -> f32 {
    f32::from_bits(WORLD_R_BITS.load(Ordering::Relaxed))
}

/// Port of the source seed conversion. Input 0 keeps the classic world.
pub fn seed_number(input: u32) -> i32 {
    if input == 0 {
        0
    } else {
        (input as i32).wrapping_mul(2654435761u32 as i32)
    }
}

// ---------------------------------------------------------------------------
// Noise and pure height functions (ported from orig.html)
// ---------------------------------------------------------------------------

pub fn hash2(x: i32, z: i32, s: i32) -> f32 {
    let seed = SEED.load(Ordering::Relaxed);
    let mut h = x.wrapping_mul(374761393)
        ^ z.wrapping_mul(668265263)
        ^ (s + 1).wrapping_mul(1274126177u32 as i32)
        ^ seed;
    let u = h as u32 ^ ((h as u32) >> 13);
    h = (u as i32).wrapping_mul(1274126177u32 as i32);
    let u = h as u32 ^ ((h as u32) >> 16);
    (u as f32) / 4294967296.0
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn floor_i(x: f32) -> i32 {
    x.floor() as i32
}

pub fn vnoise(x: f32, z: f32, s: i32) -> f32 {
    let xi = floor_i(x);
    let zi = floor_i(z);
    let u = fade(x - xi as f32);
    let v = fade(z - zi as f32);
    let a = hash2(xi, zi, s);
    let b = hash2(xi + 1, zi, s);
    let c = hash2(xi, zi + 1, s);
    let d = hash2(xi + 1, zi + 1, s);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

pub fn fbm(mut x: f32, mut z: f32, oct: usize, s: i32) -> f32 {
    let mut a = 0.5f32;
    let mut f = 1.0f32;
    let mut sum = 0.0;
    let mut n = 0.0;
    for i in 0..oct {
        sum += a * vnoise(x * f, z * f, s + i as i32 * 17);
        n += a;
        a *= 0.5;
        f *= 2.03;
        x += 11.7;
        z -= 7.3;
    }
    sum / n
}

pub fn ridged(mut x: f32, mut z: f32, oct: usize, s: i32) -> f32 {
    let mut a = 0.5f32;
    let mut f = 1.0f32;
    let mut sum = 0.0;
    let mut n = 0.0;
    for i in 0..oct {
        let r = 1.0 - (vnoise(x * f, z * f, s + i as i32 * 29) * 2.0 - 1.0).abs();
        sum += a * r * r;
        n += a;
        a *= 0.5;
        f *= 2.1;
        x += 5.3;
        z += 2.9;
    }
    sum / n
}

/// Base height without settlement flattening.
pub fn base_h(x: f32, z: f32) -> f32 {
    let e = fbm(x * 0.00115 + 13.1, z * 0.00115 - 7.7, 5, 1);
    let hills = fbm(x * 0.0055, z * 0.0055, 3, 2);
    let mm = smoothstep(0.46, 0.72, fbm(x * 0.0006 - 91.0, z * 0.0006 + 17.0, 2, 3));
    let rg = ridged(x * 0.0024 + 5.0, z * 0.0024 + 9.0, 4, 4);
    let mut h = (e - 0.40) * 52.0 + (hills - 0.5) * 15.0 + mm * rg.powf(1.6) * 96.0;
    h += 16.0 * (-(x * x + z * z) / (430.0 * 430.0)).exp();
    {
        let r = (x * x + z * z).sqrt();
        let d = smoothstep(500.0, 1100.0, r);
        if d > 0.0 {
            let k = smoothstep(
                0.5,
                0.7,
                fbm(x * 0.00045 + 211.0, z * 0.00045 - 97.0, 2, 11),
            );
            if k > 0.0 {
                let r2 = ridged(x * 0.0017 - 41.0, z * 0.0017 + 63.0, 5, 12);
                h += d * k * (60.0 + r2 * r2 * 250.0);
            }
        }
    }
    let lx = x + 190.0;
    let lz = z - 130.0;
    h -= 24.0 * (-(lx * lx + lz * lz) / 3600.0).exp();

    let wr = world_r();
    if wr.is_finite() {
        let d = (x * x + z * z).sqrt();
        if d > wr - 260.0 {
            h = lerp(h, -24.0, smoothstep(wr - 260.0, wr + 40.0, d));
        }
    }

    let r = (x * x + z * z).sqrt();
    let far = smoothstep(300.0, 800.0, r);
    let rr = ridged(x * 0.0011 + 31.0, z * 0.0011 - 12.0, 4, 7);
    h += far
        * smoothstep(0.45, 0.75, fbm(x * 0.0004 + 53.0, z * 0.0004 - 29.0, 2, 8))
        * rr
        * rr
        * 70.0;
    let t = smoothstep(0.58, 0.72, fbm(x * 0.0009 - 17.0, z * 0.0009 + 41.0, 2, 9)) * far;
    if h > 6.0 {
        let q = h / 9.0;
        let k = q.floor();
        h = h * (1.0 - t) + (k + smoothstep(0.65, 0.95, q - k)) * 9.0 * t;
    }
    let v = (fbm(x * 0.0013 + 77.0, z * 0.0013 + 5.0, 3, 6) - 0.5).abs();
    if h > 2.0 {
        h -= (h - 1.5) * (1.0 - smoothstep(0.006, 0.05, v)) * 0.75 * far;
    }
    h
}

// ---------------------------------------------------------------------------
// Sites: Dawnrest and other landmarks
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Village,
    Capital,
    Legendary,
    Tree,
    Ruins,
    Camp,
}

impl Kind {
    pub fn from_str(s: &str) -> Kind {
        match s {
            "capital" => Kind::Capital,
            "legendary" => Kind::Legendary,
            "tree" => Kind::Tree,
            "ruins" => Kind::Ruins,
            "camp" => Kind::Camp,
            _ => Kind::Village,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Village => "Village",
            Kind::Capital => "Capital",
            Kind::Legendary => "Legendary Site",
            Kind::Tree => "Aether Tree",
            Kind::Ruins => "Ruins",
            Kind::Camp => "Camp",
        }
    }
    fn def(self) -> (f32, f32, f32, f32, f32) {
        // R, flat, clear, minH, maxH
        match self {
            Kind::Village => (170.0, 135.0, 148.0, 6.0, 30.0),
            Kind::Capital => (300.0, 250.0, 270.0, 8.0, 34.0),
            Kind::Legendary => (320.0, 268.0, 282.0, 10.0, 34.0),
            Kind::Tree => (100.0, 40.0, 66.0, 8.0, 36.0),
            Kind::Ruins => (44.0, 22.0, 30.0, 3.0, 40.0),
            Kind::Camp => (40.0, 20.0, 26.0, 3.0, 40.0),
        }
    }
    fn pad(self) -> (f32, f32) {
        match self {
            Kind::Village => (0.0, 15.0),
            Kind::Capital => (0.0, 62.0),
            Kind::Legendary => (190.0, 0.0),
            Kind::Tree => (0.0, 52.0),
            Kind::Ruins => (0.0, -17.0),
            Kind::Camp => (0.0, 24.0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Site {
    pub kind: Kind,
    pub x: f32,
    pub z: f32,
    pub rot: f32,
    pub seed: i32,
    pub h: f32,
    pub r: f32,
    pub flat: f32,
    pub clear: f32,
    pub cos: f32,
    pub sin: f32,
    pub name: String,
    pub pad_x: f32,
    pub pad_z: f32,
}

fn site_name(seed: i32) -> String {
    const A: [&str; 18] = [
        "Dawn", "Silver", "Amber", "Moss", "Stone", "High", "Willow", "Ember", "Frost", "Gold",
        "Raven", "Elder", "Star", "Mist", "Thorn", "Sun", "Oak", "Wind",
    ];
    const B: [&str; 16] = [
        "rest", "brook", "ford", "haven", "hollow", "gate", "field", "vale", "mere", "watch",
        "crest", "wick", "stead", "fall", "reach", "holm",
    ];
    let a = A[(seed as u32 as usize) % A.len()];
    let b = B[((seed as u32 >> 5) as usize) % B.len()];
    format!("{a}{b}")
}

fn mk_site(kind: Kind, x: f32, z: f32, rot: f32, seed: i32, name: Option<&str>) -> Site {
    let (r, flat, clear, min_h, max_h) = kind.def();
    let h = clamp(base_h(x, z), min_h, max_h);
    let (sin, cos) = rot.sin_cos();
    let (plx, plz) = kind.pad();
    let pad_x = x + plx * cos - plz * sin;
    let pad_z = z + plx * sin + plz * cos;
    Site {
        kind,
        x,
        z,
        rot,
        seed,
        h,
        r,
        flat,
        clear,
        cos,
        sin,
        name: name.map(|s| s.to_string()).unwrap_or_else(|| site_name(seed)),
        pad_x,
        pad_z,
    }
}

#[derive(Clone, Copy)]
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Rng(seed)
    }
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
}

fn forced(rx: i32, rz: i32) -> Option<Vec<(Kind, f32, f32, f32, &'static str)>> {
    let rot3 = 0.3f32;
    Some(match (rx, rz) {
        (0, 0) => vec![
            (Kind::Village, 30.0, 10.0, rot3, "Dawnrest"),
            (Kind::Ruins, -250.0, -210.0, 0.8, "Hollow Gate"),
        ],
        (1, 0) => vec![
            (Kind::Tree, 860.0, -80.0, 0.0, "Aether Tree"),
            (Kind::Camp, 560.0, -250.0, 1.1, "Gloomtusk Camp"),
        ],
        (-1, 0) => vec![(Kind::Capital, -720.0, 150.0, 0.2, "Silverbrook")],
        (0, 1) => vec![(Kind::Legendary, -60.0, 830.0, -std::f32::consts::FRAC_PI_2, "Aurum Citadel")],
        (1, 1) => vec![(Kind::Capital, 720.0, 720.0, 0.0, "Stormcrown")],
        (-1, 1) => vec![(Kind::Capital, -760.0, 760.0, 0.0, "Emberthrone")],
        (0, -1) => vec![(Kind::Capital, 0.0, -760.0, 0.0, "Frostspire")],
        _ => return None,
    })
}

fn gen_region(rx: i32, rz: i32) -> Vec<Site> {
    let mut sites = Vec::new();
    let seed = SEED.load(Ordering::Relaxed);
    let mut rnd = Rng::new(
        (rx.wrapping_mul(73856093) ^ rz.wrapping_mul(19349663) ^ 0x5bd1e995u32 as i32 ^ seed) as u32,
    );
    let ox = rx as f32 * REG;
    let oz = rz as f32 * REG;
    let wr = world_r();
    if let Some(f) = forced(rx, rz) {
        for (k, x, z, rot, name) in f {
            let s = (rnd.next() * 1e9) as i32;
            sites.push(mk_site(k, x, z, rot, s, Some(name)));
        }
    } else {
        let r = rnd.next();
        if r > 0.08 {
            let kind = if r < 0.45 {
                Kind::Village
            } else if r < 0.92 {
                Kind::Capital
            } else {
                Kind::Legendary
            };
            let (rr, _, _, _, _) = kind.def();
            let lim = REG * 0.5 - rr - 6.0;
            let mut best = (0.0, 0.0);
            let mut bs = 1e9f32;
            for _ in 0..8 {
                let x = ox + (rnd.next() * 2.0 - 1.0) * lim;
                let z = oz + (rnd.next() * 2.0 - 1.0) * lim;
                let b = base_h(x, z);
                let sc = (b - 14.0).abs() + if b < 4.0 { 30.0 } else { 0.0 };
                if sc < bs {
                    bs = sc;
                    best = (x, z);
                }
            }
            if (best.0 * best.0 + best.1 * best.1).sqrt() + rr + 280.0 < wr {
                let rot = rnd.next() * std::f32::consts::TAU;
                let s = (rnd.next() * 1e9) as i32;
                sites.push(mk_site(kind, best.0, best.1, rot, s, None));
            }
        }
        let r2 = rnd.next();
        if r2 > 0.3 {
            let kind = if r2 < 0.66 { Kind::Ruins } else { Kind::Camp };
            let (rr, _, _, _, _) = kind.def();
            let lim = REG * 0.5 - rr - 6.0;
            for _ in 0..8 {
                let x = ox + (rnd.next() * 2.0 - 1.0) * lim;
                let z = oz + (rnd.next() * 2.0 - 1.0) * lim;
                let mut ok = base_h(x, z) > 2.0;
                for o in &sites {
                    if ((o.x - x).powi(2) + (o.z - z).powi(2)).sqrt() < o.r + rr + 24.0 {
                        ok = false;
                    }
                }
                if ok && (x * x + z * z).sqrt() + rr + 280.0 < wr {
                    let rot = rnd.next() * std::f32::consts::TAU;
                    let s = (rnd.next() * 1e9) as i32;
                    sites.push(mk_site(kind, x, z, rot, s, None));
                    break;
                }
            }
        }
    }
    sites
}

thread_local! {
    static REGIONS: RefCell<HashMap<(i32, i32), Rc<Vec<Site>>>> = RefCell::new(HashMap::new());
}

fn region_idx(rx: i32, rz: i32) -> Rc<Vec<Site>> {
    REGIONS.with(|c| {
        let mut map = c.borrow_mut();
        if let Some(v) = map.get(&(rx, rz)) {
            return v.clone();
        }
        let v = Rc::new(gen_region(rx, rz));
        map.insert((rx, rz), v.clone());
        v
    })
}

fn region_at(x: f32, z: f32) -> Rc<Vec<Site>> {
    let rx = ((x + REG * 0.5) / REG).floor() as i32;
    let rz = ((z + REG * 0.5) / REG).floor() as i32;
    region_idx(rx, rz)
}

fn apply_site(s: &Site, mut h: f32, x: f32, z: f32) -> f32 {
    let dx = x - s.x;
    let dz = z - s.z;
    let d = (dx * dx + dz * dz).sqrt();
    if d >= s.r {
        return h;
    }
    let lx = dx * s.cos + dz * s.sin;
    let lz = -dx * s.sin + dz * s.cos;
    match s.kind {
        Kind::Legendary => {
            let ramp = 1.0 - smoothstep(0.05, 0.36, lz.atan2(lx).abs());
            let tw = lerp(2.2, 16.0, ramp);
            let mut y = s.h;
            y += 3.0 * (1.0 - smoothstep(151.0 - tw, 151.0 + tw, d));
            y += 7.0 * (1.0 - smoothstep(103.0 - tw, 103.0 + tw, d));
            y += 8.0 * (1.0 - smoothstep(54.0 - tw, 54.0 + tw, d));
            let w = 1.0 - smoothstep(s.flat, s.r, d);
            h = lerp(h, y, w);
        }
        Kind::Tree => {
            h = lerp(h, s.h, 1.0 - smoothstep(s.flat, s.r, d));
        }
        _ => {
            let w = 1.0 - smoothstep(s.flat, s.r, d);
            h = lerp(h, s.h, w);
        }
    }
    h
}

/// Terrain height including flattened settlement ground.
pub fn height_at(x: f32, z: f32) -> f32 {
    let mut h = base_h(x, z);
    let reg = region_at(x, z);
    for s in reg.iter() {
        h = apply_site(s, h, x, z);
    }
    // Skills shape the ground on top of the generated height, including inside settlements
    // (HTML `heightAt`: sites first, then `deformAt`).
    if DEF_COUNT.load(Ordering::Relaxed) != 0 {
        h += deform_at(x, z);
    }
    h
}

/// Ground the player can stand on. Below sea level, the water surface is walkable.
pub fn floor_at(x: f32, z: f32) -> f32 {
    height_at(x, z).max(0.15)
}

pub fn slope_at(x: f32, z: f32) -> f32 {
    let e = 1.2;
    let dx = (height_at(x + e, z) - height_at(x - e, z)) / (2.0 * e);
    let dz = (height_at(x, z + e) - height_at(x, z - e)) / (2.0 * e);
    (dx * dx + dz * dz).sqrt()
}

pub fn sites_near(x: f32, z: f32, range: f32) -> Vec<Site> {
    let r0 = ((x - range + REG * 0.5) / REG).floor() as i32;
    let r1 = ((x + range + REG * 0.5) / REG).floor() as i32;
    let q0 = ((z - range + REG * 0.5) / REG).floor() as i32;
    let q1 = ((z + range + REG * 0.5) / REG).floor() as i32;
    let mut out = Vec::new();
    for a in r0..=r1 {
        for b in q0..=q1 {
            for s in region_idx(a, b).iter() {
                out.push(s.clone());
            }
        }
    }
    out
}

pub fn nearest_site(x: f32, z: f32, max_dist: f32) -> Option<Site> {
    let mut best: Option<Site> = None;
    let mut bd = max_dist;
    for s in sites_near(x, z, max_dist + 100.0) {
        let d = ((s.x - x).powi(2) + (s.z - z).powi(2)).sqrt();
        if d < bd {
            bd = d;
            best = Some(s);
        }
    }
    best
}

pub fn site_clear_at(x: f32, z: f32, pad: f32) -> bool {
    let reg = region_at(x, z);
    for s in reg.iter() {
        let d = ((s.x - x).powi(2) + (s.z - z).powi(2)).sqrt();
        if d < s.clear + pad {
            return true;
        }
    }
    false
}

pub fn site_by_name(name: &str) -> Option<Site> {
    // A generated settlement can rarely roll the same name, so pick the one nearest the origin.
    sites_near(0.0, 0.0, 1300.0)
        .into_iter()
        .filter(|s| s.name == name)
        .min_by(|a, b| {
            let da = a.x * a.x + a.z * a.z;
            let db = b.x * b.x + b.z * b.z;
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
}

// ---------------------------------------------------------------------------
// Biomes and colors
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Beach,
    Meadow,
    Forest,
    Blossom,
    Steppe,
    Highland,
    Snow,
}

pub fn biome_at(x: f32, z: f32, h: f32, slope: f32) -> Biome {
    if h < 1.7 {
        return Biome::Beach;
    }
    if h > 74.0 {
        return Biome::Snow;
    }
    if h > 50.0 || slope > 0.55 {
        return Biome::Highland;
    }
    let m = fbm(x * 0.0017 + 300.0, z * 0.0017 - 200.0, 3, 5);
    if m < 0.30 {
        Biome::Steppe
    } else if m < 0.44 {
        Biome::Meadow
    } else if m < 0.62 {
        Biome::Forest
    } else {
        Biome::Blossom
    }
}

pub fn terrain_color(biome: Biome, x: f32, z: f32, h: f32, slope: f32) -> [f32; 4] {
    let n = (vnoise(x * 0.08, z * 0.08, 21) * 0.30 + 0.85) * (vnoise(x * 0.33, z * 0.33, 23) * 0.18 + 0.91);
    let patch = smoothstep(0.50, 0.82, vnoise(x * 0.022, z * 0.022, 31));
    let warm = vnoise(x * 0.05 + 9.0, z * 0.05 - 4.0, 37);
    let c: [f32; 3] = match biome {
        Biome::Beach => {
            let wet = smoothstep(0.4, 2.2, h);
            let base = rgb(0xE3CD96);
            [
                lerp(base[0] * 0.70, base[0], wet),
                lerp(base[1] * 0.70, base[1], wet),
                lerp(base[2] * 0.66, base[2], wet),
            ]
        }
        Biome::Meadow => {
            let a = rgb(0x3B7E2C);
            let b = rgb(0x7FB340);
            [lerp(a[0], b[0], patch), lerp(a[1], b[1], patch), lerp(a[2], b[2], patch)]
        }
        Biome::Forest => {
            let a = rgb(0x245C26);
            let b = rgb(0x447A34);
            [lerp(a[0], b[0], patch), lerp(a[1], b[1], patch), lerp(a[2], b[2], patch)]
        }
        Biome::Blossom => {
            let a = rgb(0x5E7F34);
            let b = rgb(0x9A8C4A);
            [lerp(a[0], b[0], patch), lerp(a[1], b[1], patch), lerp(a[2], b[2], patch)]
        }
        Biome::Steppe => {
            let a = rgb(0x878B52);
            let b = rgb(0xA9A162);
            [lerp(a[0], b[0], patch * 0.6), lerp(a[1], b[1], patch * 0.6), lerp(a[2], b[2], patch * 0.6)]
        }
        Biome::Highland => {
            let rock = rgb(0x8A847A);
            let rock2 = rgb(0x6E6A66);
            let grass = rgb(0x4C6E38);
            let t = smoothstep(0.45, 1.15, slope);
            let r0 = lerp(rock[0], rock2[0], warm);
            let r1 = lerp(rock[1], rock2[1], warm);
            let r2 = lerp(rock[2], rock2[2], warm);
            let g = (1.0 - t) * smoothstep(0.50, 0.80, vnoise(x * 0.06, z * 0.06, 41));
            [lerp(r0, grass[0], g), lerp(r1, grass[1], g), lerp(r2, grass[2], g)]
        }
        Biome::Snow => {
            let s = (h - 74.0) / 40.0;
            let rock = rgb(0x8D929B);
            [
                lerp(0.88, rock[0], clamp(s, 0.0, 0.45)),
                lerp(0.91, rock[1], clamp(s, 0.0, 0.45)),
                lerp(0.95, rock[2], clamp(s, 0.0, 0.45)),
            ]
        }
    };
    let dark = clamp(1.0 - slope * 0.24, 0.74, 1.0) * n;
    let mut c = [clamp(c[0] * dark, 0.0, 1.0), clamp(c[1] * dark, 0.0, 1.0), clamp(c[2] * dark, 0.0, 1.0)];
    // Scorch, frost, ash and doom marks left by skills (HTML `deformMark`).
    if let Some((mark, w)) = deform_mark(x, z) {
        let mc = mark_color(mark);
        let k = (w * (0.75 + (n - 0.85) * 0.25)).clamp(0.0, 1.0);
        for i in 0..3 {
            c[i] = lerp(c[i], mc[i], k);
        }
    }
    rgba(
        ((c[0] * 255.0) as u32) << 16 | ((c[1] * 255.0) as u32) << 8 | (c[2] * 255.0) as u32,
        1.0,
    )
}

// ---------------------------------------------------------------------------
// Collision boxes and settlements
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct BoxCollider {
    pub x: f32,
    pub z: f32,
    pub hw: f32,
    pub hd: f32,
    pub c: f32,
    pub s: f32,
}

impl BoxCollider {
    pub fn new(x: f32, z: f32, hw: f32, hd: f32, yaw: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        Self { x, z, hw, hd, c, s }
    }
    /// Push a circle at (px,pz) out of this rotated box. Returns the corrected position.
    pub fn resolve(&self, px: f32, pz: f32, r: f32) -> (f32, f32) {
        let dx = px - self.x;
        let dz = pz - self.z;
        // mesh::box_yaw uses x' = x*c + z*s, z' = -x*s + z*c
        let lx = dx * self.c - dz * self.s;
        let lz = dx * self.s + dz * self.c;
        let ox = self.hw + r - lx.abs();
        let oz = self.hd + r - lz.abs();
        if ox <= 0.0 || oz <= 0.0 {
            return (px, pz);
        }
        let (nlx, nlz) = if ox < oz {
            (lx + ox * lx.signum(), lz)
        } else {
            (lx, lz + oz * lz.signum())
        };
        // inverse rotation
        let wx = nlx * self.c + nlz * self.s;
        let wz = -nlx * self.s + nlz * self.c;
        (self.x + wx, self.z + wz)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Structure {
    pub lx: f32,
    pub lz: f32,
    pub hx: f32,
    pub hz: f32,
    pub style: u8,
}

/// Houses in local coordinates for a village or capital.
pub fn house_layout(kind: Kind) -> Vec<Structure> {
    match kind {
        Kind::Village => vec![
            Structure { lx: -32.0, lz: -22.0, hx: 4.3, hz: 3.4, style: 0 },
            Structure { lx: 30.0, lz: -34.0, hx: 4.0, hz: 3.2, style: 1 },
            Structure { lx: 48.0, lz: 10.0, hx: 4.4, hz: 3.3, style: 2 },
            Structure { lx: -20.0, lz: 42.0, hx: 4.0, hz: 3.2, style: 3 },
            Structure { lx: 22.0, lz: 50.0, hx: 4.3, hz: 3.4, style: 0 },
            Structure { lx: -52.0, lz: 14.0, hx: 4.0, hz: 3.0, style: 1 },
        ],
        Kind::Capital => vec![
            Structure { lx: -58.0, lz: -46.0, hx: 5.0, hz: 4.0, style: 0 },
            Structure { lx: -10.0, lz: -70.0, hx: 5.2, hz: 4.2, style: 1 },
            Structure { lx: 54.0, lz: -52.0, hx: 5.0, hz: 4.0, style: 2 },
            Structure { lx: -82.0, lz: 6.0, hx: 4.8, hz: 4.0, style: 3 },
            Structure { lx: 80.0, lz: 14.0, hx: 5.0, hz: 4.2, style: 0 },
            Structure { lx: -48.0, lz: 64.0, hx: 5.0, hz: 4.2, style: 1 },
            Structure { lx: 34.0, lz: 82.0, hx: 5.0, hz: 4.0, style: 2 },
            Structure { lx: 82.0, lz: 72.0, hx: 4.8, hz: 4.0, style: 3 },
        ],
        _ => Vec::new(),
    }
}

pub fn rot_local(s: &Site, lx: f32, lz: f32) -> (f32, f32) {
    (s.x + lx * s.cos - lz * s.sin, s.z + lx * s.sin + lz * s.cos)
}

/// Collision boxes for structures near a point.
pub fn colliders_near(x: f32, z: f32) -> Vec<BoxCollider> {
    let mut out = Vec::new();
    for s in sites_near(x, z, 360.0) {
        if ((s.x - x).powi(2) + (s.z - z).powi(2)).sqrt() > s.r + 80.0 {
            continue;
        }
        let yaw = -s.rot;
        let houses = house_layout(s.kind);
        for h in houses {
            let (px, pz) = rot_local(&s, h.lx, h.lz);
            let hy = height_at(px, pz);
            out.push(BoxCollider::new(px, pz, h.hx + 0.35, h.hz + 0.35, yaw));
            let _ = hy;
        }
        if s.kind == Kind::Capital {
            let (px, pz) = rot_local(&s, 0.0, 0.0);
            out.push(BoxCollider::new(px, pz, 7.5, 6.5, yaw));
        }
        match s.kind {
            Kind::Tree => out.push(BoxCollider::new(s.x, s.z, 13.0, 13.0, 0.0)),
            Kind::Legendary => {
                let (px, pz) = rot_local(&s, 0.0, 0.0);
                out.push(BoxCollider::new(px, pz, 24.0, 24.0, yaw));
            }
            Kind::Ruins => {
                let (px, pz) = rot_local(&s, 0.0, 0.0);
                out.push(BoxCollider::new(px, pz, 2.0, 2.0, yaw));
            }
            _ => {}
        }
    }
    out
}

const ROOF_COLORS: [u32; 5] = [0x8A3038, 0x34527A, 0x3F6146, 0x9A5A32, 0x5C3A78];

fn shade(c: [f32; 4], f: f32) -> [f32; 4] {
    [(c[0] * f).min(1.0), (c[1] * f).min(1.0), (c[2] * f).min(1.0), c[3]]
}

fn add_house(mb: &mut MeshBuilder, x: f32, z: f32, y: f32, hx: f32, hz: f32, yaw: f32, style: u8) {
    let wall = match style % 3 {
        0 => rgba(0xE4D4B0, 1.0),
        1 => rgba(0xD9CAB2, 1.0),
        _ => rgba(0xEADBBA, 1.0),
    };
    let wall_dark = rgba(0x7E6B54, 1.0);
    let stone = rgba(0xA59780, 1.0);
    let wood = rgba(0x4A3223, 1.0);
    let wood_light = rgba(0x6E4E35, 1.0);
    let roof = rgba(ROOF_COLORS[(style as usize) % ROOF_COLORS.len()], 1.0);
    let roof_dark = shade(roof, 0.70);
    let win = rgba(0xFFD27A, 1.0);
    let leaf = rgba(0x3E7A3A, 1.0);
    let (s, c) = yaw.sin_cos();
    let loc = |lx: f32, lz: f32| V3::new(x + lx * c + lz * s, y, z - lx * s + lz * c);
    let bx = |mb: &mut MeshBuilder, lx: f32, lz: f32, wy: f32, ax: f32, ay: f32, az: f32, col: [f32; 4]| {
        let p = loc(lx, lz);
        mb.box_yaw(V3::new(p.x, wy, p.z), ax, ay, az, yaw, col);
    };
    // stone plinth, corner quoins and timber-framed ground floor
    mb.set_mat(MAT_STONE);
    bx(mb, 0.0, 0.0, y + 0.28, hx + 0.16, 0.28, hz + 0.16, wall_dark);
    for sx in [-1.0f32, 1.0] {
        bx(mb, sx * (hx + 0.10), hz + 0.10, y + 0.78, 0.20, 0.40, 0.20, stone);
        bx(mb, sx * (hx + 0.10), -hz - 0.10, y + 0.78, 0.20, 0.40, 0.20, stone);
    }
    mb.set_mat(MAT_PLASTER);
    bx(mb, 0.0, 0.0, y + 1.50, hx, 1.30, hz, wall);
    mb.set_mat(MAT_WOOD);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            bx(mb, sx * hx, sz * hz, y + 1.50, 0.17, 1.30, 0.17, wood);
        }
        bx(mb, sx * hx, 0.0, y + 1.50, 0.13, 1.30, 0.13, wood);
    }
    // horizontal timber band under the jetty
    for sz in [-1.0f32, 1.0] {
        bx(mb, 0.0, sz * (hz + 0.03), y + 2.70, hx + 0.04, 0.09, 0.07, wood);
    }
    // jettied upper floor that overhangs the ground floor
    let ux = hx * 1.07;
    let uz = hz * 1.07;
    mb.set_mat(MAT_PLASTER);
    bx(mb, 0.0, 0.0, y + 3.52, ux, 0.72, uz, wall);
    mb.set_mat(MAT_WOOD);
    bx(mb, 0.0, uz + 0.05, y + 3.52, ux + 0.04, 0.10, 0.06, wood);
    bx(mb, 0.0, -uz - 0.05, y + 3.52, ux + 0.04, 0.10, 0.06, wood);
    for sx in [-1.0f32, 1.0] {
        bx(mb, sx * (ux + 0.05), 0.0, y + 3.52, 0.06, 0.10, uz + 0.04, wood);
        bx(mb, sx * 0.45 * ux, uz + 0.07, y + 3.52, 0.10, 0.72, 0.06, wood);
        bx(mb, sx * 0.45 * ux, -uz - 0.07, y + 3.52, 0.10, 0.72, 0.06, wood);
    }
    // door with stone jambs, lintel, step, a raised panel and a brass handle
    bx(mb, 0.0, hz + 0.07, y + 0.98, 0.62, 0.98, 0.08, wood);
    bx(mb, 0.0, hz + 0.11, y + 1.12, 0.44, 0.62, 0.04, wood_light);
    mb.set_mat(MAT_STONE);
    bx(mb, 0.0, hz + 0.10, y + 2.02, 0.86, 0.11, 0.12, wall_dark);
    for sx in [-1.0f32, 1.0] {
        bx(mb, sx * 0.76, hz + 0.10, y + 1.00, 0.13, 1.00, 0.12, stone);
    }
    bx(mb, 0.0, hz + 0.36, y + 0.14, 0.86, 0.14, 0.30, stone);
    mb.set_mat(MAT_EMISSIVE);
    bx(mb, 0.30, hz + 0.16, y + 0.98, 0.05, 0.05, 0.035, rgba(0xE8B84E, 1.0));
    // timber window frames and sills, front, back and sides
    mb.set_mat(MAT_WOOD);
    for sx in [-0.60f32, 0.60] {
        for zz in [hz + 0.08, -hz - 0.08] {
            bx(mb, sx * hx, zz, y + 1.86, 0.48, 0.08, 0.11, wood);
            bx(mb, sx * hx, zz, y + 0.99, 0.50, 0.07, 0.12, wood_light);
            for ox in [-0.45f32, 0.45] {
                bx(mb, sx * hx + ox, zz, y + 1.42, 0.075, 0.46, 0.11, wood);
            }
        }
        for zz in [uz + 0.08, -uz - 0.08] {
            bx(mb, sx * ux, zz, y + 4.04, 0.56, 0.08, 0.11, wood);
            bx(mb, sx * ux, zz, y + 3.08, 0.58, 0.07, 0.12, wood_light);
            for ox in [-0.53f32, 0.53] {
                bx(mb, sx * ux + ox, zz, y + 3.56, 0.075, 0.52, 0.11, wood);
            }
        }
    }
    for sz in [-0.55f32, 0.55] {
        for sx in [-1.0f32, 1.0] {
            bx(mb, sx * (ux + 0.08), sz * uz, y + 4.04, 0.11, 0.08, 0.50, wood);
            bx(mb, sx * (ux + 0.08), sz * uz, y + 3.08, 0.11, 0.07, 0.52, wood_light);
            for o in [-0.46f32, 0.46] {
                bx(mb, sx * (ux + 0.08), sz * uz + o, y + 3.56, 0.11, 0.52, 0.075, wood);
            }
        }
    }
    // flower boxes under the front windows
    let bloom = if style % 2 == 0 { rgba(0xFF8FB4, 1.0) } else { rgba(0xFFD964, 1.0) };
    for sx in [-0.60f32, 0.60] {
        bx(mb, sx * hx, hz + 0.21, y + 0.84, 0.44, 0.10, 0.13, wood);
        bx(mb, sx * ux, uz + 0.21, y + 2.90, 0.50, 0.10, 0.13, wood);
    }
    mb.set_mat(MAT_LEAF);
    for sx in [-0.60f32, 0.60] {
        bx(mb, sx * hx, hz + 0.21, y + 0.98, 0.38, 0.09, 0.10, leaf);
        bx(mb, sx * ux, uz + 0.21, y + 3.04, 0.44, 0.09, 0.10, leaf);
    }
    mb.set_mat(MAT_DETAIL);
    for sx in [-0.60f32, 0.60] {
        for ox in [-0.26f32, 0.0, 0.26] {
            bx(mb, sx * hx + ox, hz + 0.23, y + 1.09, 0.065, 0.065, 0.065, bloom);
            bx(mb, sx * ux + ox, uz + 0.23, y + 3.15, 0.065, 0.065, 0.065, bloom);
        }
    }
    // warm lit windows: ground floor and upper floor, front, back and sides
    mb.set_mat(MAT_EMISSIVE);
    for sx in [-0.60f32, 0.60] {
        bx(mb, sx * hx, hz + 0.08, y + 1.42, 0.36, 0.38, 0.07, win);
        bx(mb, sx * hx, -hz - 0.08, y + 1.42, 0.36, 0.38, 0.07, win);
        bx(mb, sx * ux, uz + 0.08, y + 3.56, 0.44, 0.44, 0.07, win);
        bx(mb, sx * ux, -uz - 0.08, y + 3.56, 0.44, 0.44, 0.07, win);
    }
    for sz in [-0.55f32, 0.55] {
        bx(mb, ux + 0.08, sz * uz, y + 3.56, 0.07, 0.44, 0.40, win);
        bx(mb, -ux - 0.08, sz * uz, y + 3.56, 0.07, 0.44, 0.40, win);
    }
    // dark mullions that split each lit pane into two
    mb.set_mat(MAT_WOOD);
    for sx in [-0.60f32, 0.60] {
        bx(mb, sx * hx, hz + 0.085, y + 1.42, 0.04, 0.40, 0.08, wood);
        bx(mb, sx * hx, -hz - 0.085, y + 1.42, 0.04, 0.40, 0.08, wood);
        bx(mb, sx * ux, uz + 0.085, y + 3.56, 0.045, 0.46, 0.08, wood);
        bx(mb, sx * ux, -uz - 0.085, y + 3.56, 0.045, 0.46, 0.08, wood);
    }
    for sz in [-0.55f32, 0.55] {
        bx(mb, ux + 0.085, sz * uz, y + 3.56, 0.08, 0.46, 0.045, wood);
        bx(mb, -ux - 0.085, sz * uz, y + 3.56, 0.08, 0.46, 0.045, wood);
    }
    // steep slate roof with an overhanging eave, hip trim and a gold finial
    let eave_x = ux + 0.75;
    let eave_z = uz + 0.75;
    let roof_h = 2.9 + hx * 0.16;
    mb.set_mat(MAT_ROOF);
    mb.pyramid(V3::new(x, y + 4.22, z), eave_x, eave_z, roof_h, roof);
    mb.box_yaw(V3::new(x, y + 4.26, z), eave_x + 0.03, 0.09, eave_z + 0.03, yaw, roof_dark);
    let apex_y = y + 4.22 + roof_h;
    mb.cone(V3::new(x, apex_y - 0.25, z), 0.20, 0.80, 6, rgba(0xD8B25A, 1.0));
    mb.set_mat(0.0);
    mb.ellipsoid(V3::new(x, apex_y + 0.58, z), V3::new(0.17, 0.17, 0.17), 6, 3, rgba(0xF2CF72, 1.0), 0.0);
    // wooden hip boards along the four roof corners
    mb.set_mat(MAT_WOOD);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c0 = loc(sx * eave_x * 0.90, sz * eave_z * 0.90);
            mb.beam(V3::new(c0.x, y + 4.32, c0.z), V3::new(x, apex_y - 0.04, z), 0.085, wood);
        }
    }
    // front dormer
    let p = loc(0.0, uz * 0.52);
    let dy = y + 4.9;
    mb.set_mat(MAT_PLASTER);
    mb.box_yaw(V3::new(p.x, dy, p.z), 0.55, 0.55, 0.50, yaw, wall);
    mb.set_mat(MAT_ROOF);
    mb.pyramid(V3::new(p.x, dy + 0.55, p.z), 0.78, 0.68, 0.85, roof_dark);
    mb.set_mat(MAT_WOOD);
    mb.box_yaw(V3::new(p.x, dy - 0.10, p.z + 0.02), 0.52, 0.06, 0.52, yaw, wood_light);
    mb.set_mat(MAT_EMISSIVE);
    let p = loc(0.0, uz * 0.52 + 0.52);
    mb.box_yaw(V3::new(p.x, dy, p.z), 0.28, 0.30, 0.06, yaw, win);
    // stone chimney with a banded shaft, a cap and a dark flue
    mb.set_mat(MAT_STONE);
    let p = loc(hx * 0.55, -hz * 0.35);
    mb.box_yaw(V3::new(p.x, y + 6.3, p.z), 0.36, 1.6, 0.36, yaw, wall_dark);
    mb.box_yaw(V3::new(p.x, y + 6.95, p.z), 0.43, 0.12, 0.43, yaw, stone);
    mb.set_mat(MAT_ROOF);
    mb.box_yaw(V3::new(p.x, y + 7.95, p.z), 0.48, 0.14, 0.48, yaw, roof_dark);
    mb.set_mat(0.0);
    mb.box_yaw(V3::new(p.x, y + 8.12, p.z), 0.27, 0.03, 0.27, yaw, rgba(0x241C18, 1.0));
    // a low yard fence with a gate gap in front of the door
    add_yard_fence(mb, &loc, yaw, hz, hx);
    // some houses carry a round corner tower with a tall conical roof
    if style % 2 == 1 {
        let p = loc(-hx * 1.02, -hz * 0.85);
        let ty = height_at(p.x, p.z) - 0.2;
        add_tower(mb, p.x, p.z, ty, 1.7, 7.6, 3.4, roof);
    }
    mb.set_mat(0.0);
}

/// Low timber fence along the front of a house, with posts, caps, two rails and a gate gap.
fn add_yard_fence(mb: &mut MeshBuilder, loc: &dyn Fn(f32, f32) -> V3, yaw: f32, hz: f32, hx: f32) {
    let wood = rgba(0x6E4E35, 1.0);
    let wood_dark = rgba(0x4A3223, 1.0);
    let fz = hz + 2.5;
    mb.set_mat(MAT_WOOD);
    for sgn in [-1.0f32, 1.0] {
        let x0 = sgn * 1.0;
        let x1 = sgn * (hx + 1.0);
        let n = 4;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let p = loc(x0 + (x1 - x0) * t, fz);
            let gy = height_at(p.x, p.z);
            mb.box_yaw(V3::new(p.x, gy + 0.55, p.z), 0.09, 0.62, 0.09, yaw, wood_dark);
            mb.box_yaw(V3::new(p.x, gy + 1.20, p.z), 0.14, 0.06, 0.14, yaw, wood);
            if k < n {
                let p2 = loc(x0 + (x1 - x0) * ((k + 1) as f32 / n as f32), fz);
                let gy2 = height_at(p2.x, p2.z);
                let mx = (p.x + p2.x) * 0.5;
                let mz = (p.z + p2.z) * 0.5;
                let my = (gy + gy2) * 0.5;
                let half = (p2.x - p.x).hypot(p2.z - p.z) * 0.5 + 0.05;
                let fyaw = -(p2.z - p.z).atan2(p2.x - p.x);
                mb.box_yaw(V3::new(mx, my + 0.88, mz), half, 0.055, 0.05, fyaw, wood);
                mb.box_yaw(V3::new(mx, my + 0.46, mz), half, 0.055, 0.05, fyaw, wood);
            }
        }
    }
    mb.set_mat(0.0);
}

/// Round stone tower with a tall conical roof, like the towers around the settlements.
fn add_tower(mb: &mut MeshBuilder, x: f32, z: f32, y: f32, radius: f32, height: f32, roof_h: f32, roof_col: [f32; 4]) {
    let stone = rgba(0xCFC4AC, 1.0);
    let stone_dark = rgba(0x958974, 1.0);
    let wood = rgba(0x4A3223, 1.0);
    let win = rgba(0xFFD27A, 1.0);
    let roof_dark = shade(roof_col, 0.72);
    let stone_light = rgba(0xE0D6BF, 1.0);
    mb.set_mat(MAT_STONE);
    mb.prism(V3::new(x, y - 0.6, z), radius * 1.10, radius, height + 0.6, 12, stone);
    mb.prism(V3::new(x, y - 0.2, z), radius * 1.18, radius * 1.15, 1.3, 12, stone_dark);
    // mid-height string course that breaks up the tall stone shaft
    mb.prism(V3::new(x, y + height * 0.52, z), radius * 1.09, radius * 1.09, 0.42, 12, stone_light);
    mb.prism(V3::new(x, y + height - 1.3, z), radius * 1.16, radius * 1.16, 1.3, 12, stone_dark);
    mb.set_mat(MAT_WOOD);
    mb.prism(V3::new(x, y + height, z), radius * 1.26, radius * 1.10, 0.55, 12, wood);
    mb.set_mat(MAT_ROOF);
    mb.cone(V3::new(x, y + height + 0.5, z), radius * 1.36, roof_h, 12, roof_col);
    mb.prism(V3::new(x, y + height + 0.4, z), radius * 1.40, radius * 1.36, 0.22, 12, roof_dark);
    // gold finial at the cone tip
    mb.set_mat(0.0);
    mb.ellipsoid(V3::new(x, y + height + 0.5 + roof_h + 0.18, z), V3::new(radius * 0.10, radius * 0.10, radius * 0.10), 6, 3, rgba(0xF2CF72, 1.0), 0.0);
    // timber door with a stone lintel on the +X face, near the ground
    mb.set_mat(MAT_WOOD);
    let dx = x + radius * 1.04;
    mb.box_yaw(V3::new(dx, y + 1.35, z), 0.14, 1.35, radius * 0.34, 0.0, wood);
    mb.set_mat(MAT_STONE);
    mb.box_yaw(V3::new(dx + 0.05, y + 2.82, z), 0.20, 0.16, radius * 0.46, 0.0, stone_dark);
    // warm windows in timber frames, evenly spaced around the shaft
    mb.set_mat(MAT_WOOD);
    for k in 0..3 {
        let a = k as f32 * 2.1 + radius;
        let wy = y + height * (0.42 + 0.17 * k as f32);
        let wx = x + a.cos() * radius * 0.94;
        let wz = z + a.sin() * radius * 0.94;
        mb.box_yaw(V3::new(wx, wy, wz), 0.44, 0.72, 0.08, -a + std::f32::consts::FRAC_PI_2, wood);
    }
    mb.set_mat(MAT_EMISSIVE);
    for k in 0..3 {
        let a = k as f32 * 2.1 + radius;
        let wy = y + height * (0.42 + 0.17 * k as f32);
        let wx = x + a.cos() * radius * 0.98;
        let wz = z + a.sin() * radius * 0.98;
        mb.box_yaw(V3::new(wx, wy, wz), 0.28, 0.55, 0.10, -a + std::f32::consts::FRAC_PI_2, win);
    }
    mb.set_mat(0.0);
}

/// Faceted glowing crystal: a narrow base ring, a bulging ring at one third height and a pointed
/// tip. Each side facet gets its own brightness, so it reads as a cut gem instead of a flat prism.
/// All faces use MAT_EMISSIVE (unlit); return value is the tip position.
fn crystal_shard(mb: &mut MeshBuilder, base: V3, r: f32, h: f32, sides: usize, seed: f32) -> V3 {
    let tau = std::f32::consts::TAU;
    let mut ring = Vec::with_capacity(sides);
    let mut low = Vec::with_capacity(sides);
    for i in 0..sides {
        let a = i as f32 * tau / sides as f32 + seed;
        let rr = r * (0.86 + 0.22 * ((i as f32 * 2.3 + seed * 3.0).sin().abs()));
        ring.push(V3::new(base.x + a.cos() * rr, base.y + h * 0.34, base.z + a.sin() * rr));
        let a2 = a + 0.22;
        low.push(V3::new(base.x + a2.cos() * r * 0.50, base.y, base.z + a2.sin() * r * 0.50));
    }
    let tip = V3::new(base.x + 0.10 * r, base.y + h, base.z - 0.06 * r);
    for i in 0..sides {
        let j = (i + 1) % sides;
        let mid = (ring[i] + ring[j]) * 0.5;
        let n = V3::new(mid.x - base.x, r * 0.25, mid.z - base.z).norm();
        let tone = [0.66f32, 0.86, 0.98, 0.76][i % 4];
        let c_lo = [0.34 * tone, 0.80 * tone, 0.92 * tone, 1.0];
        let c_hi = [0.50 * tone + 0.16, 0.93 * tone, 1.0, 1.0];
        mb.quad_n(low[i], ring[i], ring[j], low[j], n, c_lo);
        mb.tri_n(ring[i], tip, ring[j], n, n, n, c_hi);
    }
    tip
}

fn add_crystal_beacon(mb: &mut MeshBuilder, x: f32, z: f32, big: bool) {
    let y = height_at(x, z);
    let stone = rgba(0x5A6070, 1.0);
    let stone2 = rgba(0x454B5C, 1.0);
    let stone_dark = rgba(0x363B48, 1.0);
    let glow = rgba(0x9FFFE0, 1.0);
    let rad = if big { 2.5 } else { 1.7 };
    let hgt = if big { 8.4 } else { 5.4 };
    mb.set_mat(MAT_STONE);
    // stepped octagonal stone plinth with a dark base ring
    mb.prism(V3::new(x, y - 0.18, z), rad * 1.7, rad * 1.55, 0.32, 8, stone_dark);
    mb.prism(V3::new(x, y + 0.14, z), rad * 1.55, rad * 1.35, 0.38, 8, stone2);
    mb.prism(V3::new(x, y + 0.52, z), rad * 1.24, rad * 1.04, 0.34, 8, stone);
    // small corner buttresses
    for k in 0..4 {
        let a = k as f32 * 1.571;
        mb.box_yaw(V3::new(x + a.cos() * rad * 0.95, y + 0.7, z + a.sin() * rad * 0.95), 0.35, 0.6, 0.35, 0.0, stone2);
    }
    mb.set_mat(MAT_CRYSTAL);
    let base = V3::new(x, y + 0.86, z);
    crystal_shard(mb, base, rad * 0.62, hgt, 5, 0.3);
    // small side shards leaning out around the main crystal
    for k in 0..4 {
        let a = 2.1 * k as f32 + 0.6;
        let p = V3::new(x + a.cos() * rad * 0.62, y + 0.7, z + a.sin() * rad * 0.62);
        crystal_shard(mb, p, rad * 0.22, hgt * (0.30 + 0.08 * (k % 2) as f32), 4, a);
    }
    // glowing ring of motes at the base
    let mut gl = MeshBuilder::new();
    gl.set_mat(MAT_EMISSIVE);
    for k in 0..8 {
        let a = k as f32 * 0.785;
        let d = rad * 0.95;
        gl.ellipsoid(V3::new(x + a.cos() * d, y + 1.0, z + a.sin() * d), V3::splat(0.18), 4, 2, glow, 0.0);
    }
    mb.append_mesh(gl);
    mb.set_mat(0.0);
}

fn add_giant_tree(mb: &mut MeshBuilder, x: f32, z: f32) {
    let y = height_at(x, z);
    let bark = rgba(0x5B3D2A, 1.0);
    let bark2 = rgba(0x3F2A1F, 1.0);
    let leaf = rgba(0x2D8B58, 1.0);
    let leaf2 = rgba(0x48B27A, 1.0);
    let glow = rgba(0x9FFFE0, 1.0);
    mb.prism(V3::new(x, y - 1.0, z), 12.5, 8.0, 26.0, 10, bark);
    mb.prism(V3::new(x + 1.5, y + 24.0, z - 0.5), 7.5, 5.2, 22.0, 9, bark2);
    // buttress roots
    for i in 0..7 {
        let a = i as f32 * std::f32::consts::TAU / 7.0;
        let p = V3::new(x + a.cos() * 13.0, y + 0.2, z + a.sin() * 13.0);
        mb.beam(V3::new(x + a.cos() * 5.0, y + 5.0, z + a.sin() * 5.0), p, 2.0, bark2);
    }
    // canopy
    let mut rnd = Rng::new(0x51A7E);
    for i in 0..11 {
        let a = rnd.next() * std::f32::consts::TAU;
        let d = (0.2 + rnd.next() * 0.8) * 34.0;
        let yy = y + 40.0 + rnd.next() * 15.0 - d * 0.15;
        let rr = 13.0 + rnd.next() * 10.0;
        mb.ellipsoid(
            V3::new(x + a.cos() * d, yy, z + a.sin() * d),
            V3::new(rr, rr * 0.62, rr),
            7,
            4,
            if i % 3 == 0 { leaf2 } else { leaf },
            a,
        );
    }
    // hanging luminous fruit
    for i in 0..18 {
        let a = i as f32 * 2.4;
        let d = 16.0 + (i % 5) as f32 * 4.0;
        let yy = y + 34.0 - (i % 4) as f32 * 4.0;
        mb.ellipsoid(V3::new(x + a.cos() * d, yy, z + a.sin() * d), V3::splat(0.75), 5, 3, glow, 0.0);
    }
    let _ = (Kind::Tree, glow);
}

fn add_site_landmark(mb: &mut MeshBuilder, s: &Site) {
    let yaw = -s.rot;
    match s.kind {
        Kind::Village | Kind::Capital => {
            for h in house_layout(s.kind) {
                let (px, pz) = rot_local(s, h.lx, h.lz);
                let y = height_at(px, pz) - 0.15;
                add_house(mb, px, pz, y, h.hx, h.hz, yaw, h.style);
            }
            if s.kind == Kind::Capital {
                let (px, pz) = rot_local(s, 0.0, 0.0);
                let y = height_at(px, pz) - 0.1;
                let stone = rgba(0x9A9488, 1.0);
                let stone2 = rgba(0x736D62, 1.0);
                let roof = rgba(0x2E4F7A, 1.0);
                let win = rgba(0xFFD27A, 1.0);
                mb.set_mat(MAT_STONE);
                mb.box_yaw(V3::new(px, y + 6.5, pz), 9.0, 6.5, 8.0, yaw, stone);
                mb.box_yaw(V3::new(px, y + 0.6, pz), 10.0, 0.6, 9.0, yaw, stone2);
                mb.box_yaw(V3::new(px, y + 13.4, pz), 10.0, 0.45, 9.0, yaw, stone2);
                mb.set_mat(MAT_ROOF);
                mb.pyramid(V3::new(px, y + 13.85, pz), 10.6, 9.6, 8.0, roof);
                mb.set_mat(MAT_EMISSIVE);
                mb.prism(V3::new(px, y + 21.8, pz), 0.35, 0.08, 7.0, 6, win);
                for k in 0..3 {
                    let px2 = px + (k as f32 - 1.0) * 5.0;
                    mb.box_yaw(V3::new(px2, y + 8.0, pz + 8.05), 1.2, 2.6, 0.08, yaw, win);
                }
                // Round towers ring the capital.
                let blue = rgba(0x34527A, 1.0);
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::TAU / 8.0 + s.rot + 0.35;
                    let tx = s.x + a.cos() * 118.0;
                    let tz = s.z + a.sin() * 118.0;
                    let ty = height_at(tx, tz) - 0.2;
                    let big = k % 2 == 0;
                    add_tower(mb, tx, tz, ty, if big { 7.0 } else { 5.0 }, if big { 21.0 } else { 15.0 }, if big { 9.0 } else { 7.0 }, blue);
                    // curtain wall to the next tower
                    let a2 = (k + 1) as f32 * std::f32::consts::TAU / 8.0 + s.rot + 0.35;
                    let bx = s.x + a2.cos() * 118.0;
                    let bz = s.z + a2.sin() * 118.0;
                    let mx = (tx + bx) * 0.5;
                    let mz = (tz + bz) * 0.5;
                    let dx = bx - tx;
                    let dz = bz - tz;
                    let half = (dx * dx + dz * dz).sqrt() * 0.5;
                    let wy = height_at(mx, mz);
                    mb.set_mat(MAT_STONE);
                    mb.box_yaw(V3::new(mx, wy + 2.6, mz), half, 4.2, 2.4, (-dz).atan2(dx), stone);
                    // crenellations along the wall top
                    for c in 0..5 {
                        let t = (c as f32 + 0.5) / 5.0 - 0.5;
                        let cx = mx + dx * t;
                        let cz = mz + dz * t;
                        mb.box_yaw(V3::new(cx, wy + 7.4, cz), 1.7, 0.6, 2.5, (-dz).atan2(dx), stone2);
                    }
                }
            }
        }
        Kind::Tree => add_giant_tree(mb, s.x, s.z),
        Kind::Legendary => {
            let (px, pz) = rot_local(s, 0.0, 0.0);
            let y = height_at(px, pz) - 0.2;
            let stone = rgba(0x9B8E76, 1.0);
            let stone2 = rgba(0x8A7E66, 1.0);
            let stone_dark = rgba(0x6B6250, 1.0);
            let gold = rgba(0xD9B25E, 1.0);
            let gold2 = rgba(0xF2D38A, 1.0);
            let glow = rgba(0xFFE9A8, 1.0);
            let cyan = rgba(0x9FFFE0, 1.0);
            mb.set_mat(MAT_STONE);
            // stepped base with corner buttresses
            mb.box_yaw(V3::new(px, y + 1.2, pz), 30.0, 1.4, 30.0, yaw, stone_dark);
            mb.box_yaw(V3::new(px, y + 2.6, pz), 28.0, 1.2, 28.0, yaw, stone);
            for k in 0..4 {
                let a = k as f32 * 1.571;
                let cx = px + a.cos() * 13.0;
                let cz = pz + a.sin() * 13.0;
                mb.box_yaw(V3::new(cx, y + 4.0, cz), 2.6, 2.8, 2.6, yaw, stone2);
            }
            mb.box_yaw(V3::new(px, y + 6.0, pz), 21.0, 2.2, 21.0, yaw, stone);
            mb.box_yaw(V3::new(px, y + 8.6, pz), 17.0, 1.4, 17.0, yaw, stone2);
            mb.box_yaw(V3::new(px, y + 10.4, pz), 14.0, 1.6, 14.0, yaw, stone);
            // glowing rune bands on each step
            mb.set_mat(MAT_EMISSIVE);
            for k in 0..4 {
                let a = k as f32 * 1.571;
                mb.box_yaw(V3::new(px + a.cos() * 12.0, y + 6.6, pz + a.sin() * 12.0), 0.6, 0.15, 2.4, yaw + a, glow);
            }
            mb.set_mat(0.0);
            mb.box_yaw(V3::new(px, y + 15.5, pz), 7.0, 3.5, 7.0, yaw, gold);
            mb.box_yaw(V3::new(px, y + 19.2, pz), 5.0, 0.6, 5.0, yaw, gold2);
            let mut gl = MeshBuilder::new();
            gl.set_mat(MAT_EMISSIVE);
            gl.prism(V3::new(px, y + 19.8, pz), 1.6, 2.2, 12.0, 6, glow);
            gl.pyramid(V3::new(px, y + 31.8, pz), 2.15, 2.15, 5.0, glow);
            // ring of small crystals around the base
            for k in 0..8 {
                let a = k as f32 * 0.785;
                let d = 12.0;
                let cx = px + a.cos() * d;
                let cz = pz + a.sin() * d;
                let cy = height_at(cx, cz);
                gl.set_mat(MAT_CRYSTAL);
                crystal_shard(&mut gl, V3::new(cx, cy - 0.2, cz), 0.9, 4.0, 4, a);
            }
            // floating cyan orbs
            for k in 0..6 {
                let a = k as f32 * 1.047 + 0.3;
                let d = 9.0;
                gl.set_mat(MAT_EMISSIVE);
                gl.ellipsoid(V3::new(px + a.cos() * d, y + 12.0 + (k % 3) as f32 * 1.6, pz + a.sin() * d), V3::splat(0.6), 5, 3, cyan, 0.0);
            }
            mb.append_mesh(gl);
            mb.set_mat(0.0);
        }
        Kind::Ruins => {
            let (px, pz) = rot_local(s, 0.0, 0.0);
            let y = height_at(px, pz);
            let stone = rgba(0x8A8A8E, 0.95);
            let stone2 = rgba(0x737378, 0.95);
            let stone_dark = rgba(0x5A5A5E, 0.95);
            let moss = rgba(0x4E7A3A, 0.9);
            mb.set_mat(MAT_STONE);
            // four corner pillars, varied heights and breakage
            for i in 0..4 {
                let (lx, lz) = match i {
                    0 => (-9.0, -9.0),
                    1 => (9.0, -9.0),
                    2 => (-9.0, 9.0),
                    _ => (9.0, 9.0),
                };
                let (hx, hz) = rot_local(s, lx, lz);
                let hy = height_at(hx, hz);
                let broken = if i == 1 || i == 2 { 2.4 } else { 6.5 };
                mb.prism(V3::new(hx, hy - 0.3, hz), 1.5, 1.25, broken, 7, if i % 2 == 0 { stone } else { stone2 });
                // chipped cap on the standing pillars
                if i == 0 || i == 3 {
                    mb.box_yaw(V3::new(hx, hy + broken + 0.25, hz), 2.0, 0.4, 2.0, yaw, stone2);
                    mb.box_yaw(V3::new(hx, hy + broken + 0.75, hz), 1.6, 0.25, 1.6, yaw, stone_dark);
                } else {
                    // broken stub with a jagged top
                    mb.box_yaw(V3::new(hx, hy + broken + 0.15, hz), 1.7, 0.3, 1.7, yaw, stone_dark);
                }
                // moss tuft on the north face of standing pillars
                if i == 0 || i == 3 {
                    mb.set_mat(MAT_LEAF);
                    mb.ellipsoid(V3::new(hx - yaw.sin() * 1.3, hy + broken * 0.55, hz + yaw.cos() * 1.3), V3::new(0.7, 0.35, 0.7), 5, 3, moss, yaw);
                    mb.set_mat(MAT_STONE);
                }
                // rubble pile at the base of each pillar
                mb.set_mat(MAT_ROCK);
                for k in 0..3 {
                    let a = k as f32 * 2.1 + i as f32 * 0.9;
                    let rx = hx + a.cos() * (1.6 + k as f32 * 0.4);
                    let rz = hz + a.sin() * (1.6 + k as f32 * 0.4);
                    let ry = height_at(rx, rz);
                    let rr = 0.32 + 0.12 * ((i + k) % 3) as f32;
                    mb.ellipsoid(V3::new(rx, ry + rr * 0.3, rz), V3::new(rr * 1.1, rr * 0.6, rr), 5, 3, if k % 2 == 0 { stone } else { stone_dark }, a);
                }
                mb.set_mat(MAT_STONE);
            }
            // cracked central floor slab
            mb.box_yaw(V3::new(px, y + 0.18, pz), 5.0, 0.36, 5.0, yaw, stone2);
            mb.box_yaw(V3::new(px + 0.6, y + 0.20, pz - 0.4), 1.6, 0.12, 1.2, yaw + 0.3, stone_dark);
            // glowing central crystal swirl (portal)
            let mut gl = MeshBuilder::new();
            gl.set_mat(MAT_EMISSIVE);
            gl.prism(V3::new(px, y + 1.0, pz), 0.6, 0.9, 3.2, 5, rgba(0x9F7BFF, 1.0));
            gl.ellipsoid(V3::new(px, y + 0.6, pz), V3::new(1.2, 0.25, 1.2), 6, 3, rgba(0x6A4CFF, 0.7), 0.0);
            mb.append_mesh(gl);
            // stone portal arch facing the approach; the swirl disc is drawn in render.rs
            let (p1x, p1z) = rot_local(s, -2.7, 6.5);
            let (p2x, p2z) = rot_local(s, 2.7, 6.5);
            let (mx, mz) = rot_local(s, 0.0, 6.5);
            let by1 = height_at(p1x, p1z);
            let by2 = height_at(p2x, p2z);
            let my = (by1 + by2) * 0.5;
            mb.set_mat(MAT_STONE);
            // thicker pillars with bases and caps
            mb.box_yaw(V3::new(p1x, by1 - 0.15, p1z), 0.85, 0.3, 0.85, yaw, stone2);
            mb.box_yaw(V3::new(p1x, by1 + 2.1, p1z), 0.7, 2.2, 0.7, yaw, stone);
            mb.box_yaw(V3::new(p1x, by1 + 4.55, p1z), 0.9, 0.35, 0.9, yaw, stone2);
            mb.box_yaw(V3::new(p2x, by2 - 0.15, p2z), 0.85, 0.3, 0.85, yaw, stone2);
            mb.box_yaw(V3::new(p2x, by2 + 2.1, p2z), 0.7, 2.2, 0.7, yaw, stone);
            mb.box_yaw(V3::new(p2x, by2 + 4.55, p2z), 0.9, 0.35, 0.9, yaw, stone2);
            // keystone arch lintel with a carved rune
            mb.box_yaw(V3::new(mx, my + 4.4, mz), 3.6, 0.7, 0.85, yaw, stone);
            mb.box_yaw(V3::new(mx, my + 4.4, mz + 0.45), 1.2, 0.35, 0.3, yaw, stone2);
            mb.set_mat(MAT_EMISSIVE);
            mb.box_yaw(V3::new(mx, my + 4.4, mz - 0.1), 0.6, 0.2, 0.12, yaw, rgba(0x9F7BFF, 1.0));
            mb.set_mat(0.0);
        }
        Kind::Camp => {
            let y = height_at(s.x, s.z);
            let tent = rgba(0x7A4E36, 1.0);
            let tent2 = rgba(0x5C6A42, 1.0);
            let tent_dark = rgba(0x4A2E1F, 1.0);
            let wood = rgba(0x5A3F2A, 1.0);
            let stone = rgba(0x7A7A7E, 1.0);
            let (ax, az) = rot_local(s, -6.0, -2.0);
            let ay = height_at(ax, az);
            mb.set_mat(MAT_WOOD);
            // tent poles
            for k in 0..3 {
                let a = k as f32 * 2.1;
                let px = ax + a.cos() * 1.4;
                let pz = az + a.sin() * 1.4;
                mb.beam(V3::new(px, ay, pz), V3::new(ax, ay + 4.2, az), 0.12, wood);
            }
            mb.set_mat(MAT_LEAF);
            mb.cone(V3::new(ax, ay, az), 3.6, 4.2, 7, tent);
            // guy ropes
            mb.set_mat(MAT_WOOD);
            for k in 0..4 {
                let a = k as f32 * 1.57;
                let px = ax + a.cos() * 4.0;
                let pz = az + a.sin() * 4.0;
                let py = height_at(px, pz);
                mb.beam(V3::new(ax + a.cos() * 3.2, ay + 1.6, az + a.sin() * 3.2), V3::new(px, py, pz), 0.05, wood);
            }
            let (bx, bz) = rot_local(s, 6.0, 3.0);
            let by = height_at(bx, bz);
            mb.set_mat(MAT_WOOD);
            for k in 0..3 {
                let a = k as f32 * 2.1;
                let px = bx + a.cos() * 1.2;
                let pz = bz + a.sin() * 1.2;
                mb.beam(V3::new(px, by, pz), V3::new(bx, by + 3.6, bz), 0.10, wood);
            }
            mb.set_mat(MAT_LEAF);
            mb.cone(V3::new(bx, by, bz), 3.2, 3.6, 7, tent2);
            // fire pit with stone ring and embers
            let (fx, fz) = rot_local(s, 0.0, 0.0);
            let fy = height_at(fx, fz);
            mb.set_mat(MAT_STONE);
            for k in 0..8 {
                let a = k as f32 * 0.785;
                mb.box_yaw(V3::new(fx + a.cos() * 1.35, fy + 0.25, fz + a.sin() * 1.35), 0.35, 0.3, 0.35, yaw + a, stone);
            }
            // logs as seats
            for k in 0..3 {
                let a = k as f32 * 2.1 + 0.5;
                let lx = fx + a.cos() * 3.2;
                let lz = fz + a.sin() * 3.2;
                let ly = height_at(lx, lz);
                mb.set_mat(MAT_WOOD);
                mb.beam(V3::new(lx - 1.0 * a.cos(), ly + 0.4, lz - 1.0 * a.sin()), V3::new(lx + 1.0 * a.cos(), ly + 0.4, lz + 1.0 * a.sin()), 0.22, tent_dark);
            }
            // crate
            let (cx, cz) = rot_local(s, 4.0, -5.0);
            let cy = height_at(cx, cz);
            mb.set_mat(MAT_WOOD);
            mb.box_yaw(V3::new(cx, cy + 0.5, cz), 0.7, 0.5, 0.7, yaw + 0.4, tent_dark);
            mb.box_yaw(V3::new(cx, cy + 1.0, cz), 0.65, 0.06, 0.65, yaw + 0.4, wood);
            // glowing fire
            let mut gl = MeshBuilder::new();
            gl.set_mat(MAT_EMISSIVE);
            gl.ellipsoid(V3::new(fx, fy + 0.55, fz), V3::new(0.55, 0.75, 0.55), 6, 4, rgba(0xFF8A3A, 1.0), 0.0);
            gl.ellipsoid(V3::new(fx, fy + 0.95, fz), V3::new(0.35, 0.55, 0.35), 5, 3, rgba(0xFFD27A, 1.0), 0.0);
            gl.ellipsoid(V3::new(fx, fy + 0.2, fz), V3::new(0.85, 0.18, 0.85), 6, 2, rgba(0x444444, 0.6), 0.0);
            mb.append_mesh(gl);
            mb.set_mat(0.0);
        }
    }
    // A ring of boulders around settlement pads as ground props.
    if matches!(s.kind, Kind::Village | Kind::Capital | Kind::Camp) {
        let rock = rgba(0x8A857C, 1.0);
        let rock2 = rgba(0x6B665F, 1.0);
        for k in 0..4 {
            let a = k as f32 * 1.571 + s.rot + 0.6;
            let d = 11.5 + 1.3 * ((k * 5) % 3) as f32;
            let bx = s.pad_x + a.cos() * d;
            let bz = s.pad_z + a.sin() * d;
            let by = height_at(bx, bz);
            let rr = 0.58 + 0.24 * ((k * 7) % 4) as f32 / 3.0;
            mb.set_mat(MAT_ROCK);
            mb.ellipsoid(V3::new(bx, by + rr * 0.30, bz), V3::new(rr * 1.15, rr * 0.70, rr), 6, 4, if k % 2 == 0 { rock } else { rock2 }, a);
            let (q2, r2) = (bx + rr * 0.95 * a.cos(), bz + rr * 0.95 * a.sin());
            let qy = height_at(q2, r2);
            mb.ellipsoid(V3::new(q2, qy + rr * 0.16, r2), V3::new(rr * 0.52, rr * 0.42, rr * 0.56), 5, 3, rock2, a + 0.6);
            if k % 2 == 1 {
                mb.set_mat(MAT_LEAF);
                mb.ellipsoid(V3::new(bx - rr * 0.4, by + rr * 0.36, bz + rr * 0.5), V3::new(rr * 0.40, rr * 0.20, rr * 0.40), 5, 3, rgba(0x4E8A32, 1.0), a);
            }
        }
        mb.set_mat(0.0);
    }
    // Every site gets a glowing waypoint beacon on its pad.
    add_crystal_beacon(mb, s.pad_x, s.pad_z, matches!(s.kind, Kind::Tree | Kind::Legendary | Kind::Capital));
}

// ---------------------------------------------------------------------------
// Chunk meshes
// ---------------------------------------------------------------------------

fn add_tree(mb: &mut MeshBuilder, x: f32, z: f32, h: f32, biome: Biome, r: f32, seed: i32) {
    let rnd = |k: i32| hash2(seed.wrapping_mul(3).wrapping_add(k), seed.wrapping_add(k * 7), 181);
    let trunk = rgba(0x543A26, 1.0);
    let trunk_dark = rgba(0x3C2A1C, 1.0);
    let trunk_h = 2.0 + r * 1.7;
    let (snow_white, leaf_a, leaf_b) = match biome {
        Biome::Snow => (true, 0x2F5F4A, 0x7C9E94),
        Biome::Blossom => (false, 0xC8689A, 0xF6B2CE),
        Biome::Forest => (false, 0x1F5A2E, 0x3A7E42),
        Biome::Highland => (false, 0x2C5640, 0x477258),
        Biome::Steppe => (false, 0x5A7630, 0x83953E),
        _ => (false, 0x2F7029, 0x5C9B38),
    };
    let tone = 0.86 + rnd(1) * 0.30;
    let la = shade(rgba(leaf_a, 1.0), tone);
    let lb = shade(rgba(leaf_b, 1.0), tone);
    let la2 = shade(rgba(leaf_a, 1.0), tone * 0.86);
    let lb2 = shade(rgba(leaf_b, 1.0), tone * 1.08);
    // tapered trunk with a flared base
    mb.set_mat(MAT_WOOD);
    mb.prism(V3::new(x, h - 0.2, z), 0.42 + r * 0.20, 0.24 + r * 0.10, trunk_h + 0.2, 6, trunk_dark);
    mb.prism(V3::new(x, h + trunk_h - 0.4, z), 0.30 + r * 0.12, 0.20 + r * 0.08, 1.0, 6, trunk);
    let base = V3::new(x, h + trunk_h - 0.3, z);
    mb.set_mat(MAT_LEAF);
    let broadleaf = biome == Biome::Blossom || (biome == Biome::Meadow && seed % 3 == 0);
    if broadleaf {
        let rr = 1.45 + r * 0.85;
        mb.ellipsoid(base + V3::new(0.0, rr * 0.95, 0.0), V3::new(rr, rr * 0.92, rr), 7, 4, la, r * 5.0);
        for k in 0..5 {
            let a = k as f32 * 1.2566 + rnd(2 + k) * 1.2;
            let d = rr * (0.55 + rnd(8 + k) * 0.35);
            let ly = rr * (0.95 + (rnd(14 + k) - 0.5) * 0.75);
            let lr = rr * (0.50 + rnd(20 + k) * 0.22);
            let c = match k % 3 { 0 => lb, 1 => la2, _ => la };
            mb.ellipsoid(base + V3::new(a.cos() * d, ly, a.sin() * d), V3::new(lr, lr * 0.82, lr), 6, 3, c, a);
        }
        mb.ellipsoid(base + V3::new(rnd(30) * 0.5 - 0.25, rr * 1.58, rnd(31) * 0.5 - 0.25), V3::new(rr * 0.55, rr * 0.45, rr * 0.55), 6, 3, lb2, 0.0);
    } else {
        let r1 = 1.60 + r * 0.90;
        let tiers = 4usize;
        for k in 0..tiers {
            let t = k as f32 / (tiers - 1) as f32;
            let rad = r1 * (1.0 - t * 0.68);
            let ty = base.y + t * (2.7 + r * 1.45);
            let tx = x + (rnd(10 + k as i32) - 0.5) * 0.34 * t;
            let tz = z + (rnd(20 + k as i32) - 0.5) * 0.34 * t;
            let th = 2.5 - t * 0.7 + r * 0.6;
            let c = match k { 0 => la, 1 => lb, 2 => la2, _ => lb2 };
            mb.cone(V3::new(tx, ty, tz), rad, th, 7, c);
            // darker under-skirt so each tier reads as a separate layer
            mb.cone(V3::new(tx, ty, tz), rad * 0.96, th * 0.30, 7, shade(c, 0.78));
        }
        let topy = base.y + (2.7 + r * 1.45) + 1.3 + r * 0.45;
        if snow_white {
            let snow = rgba(0xEEF4FA, 1.0);
            mb.cone(V3::new(x, topy - 0.2, z), r1 * 0.20 + 0.12, 1.2 + r * 0.45, 6, snow);
        } else {
            mb.cone(V3::new(x, topy, z), r1 * 0.14 + 0.10, 1.3 + r * 0.5, 6, la2);
        }
    }
}

fn add_bush(mb: &mut MeshBuilder, x: f32, z: f32, h: f32, col: [f32; 4], r: f32, seed: i32) {
    mb.set_mat(MAT_LEAF);
    for k in 0..3 {
        let a = k as f32 * 2.1 + (seed % 7) as f32 * 0.3;
        let d = r * 0.55;
        mb.ellipsoid(
            V3::new(x + a.cos() * d, h + r * 0.38, z + a.sin() * d),
            V3::new(r, r * 0.62, r),
            6,
            3,
            shade(col, 0.82 + k as f32 * 0.12),
            a,
        );
    }
}

fn add_grass_tuft(mb: &mut MeshBuilder, x: f32, z: f32, h: f32, seed: i32) {
    mb.set_mat(MAT_GRASS);
    let col = shade(rgba(0x6DA53E, 1.0), 0.85 + (seed % 5) as f32 * 0.07);
    for k in 0..3 {
        let a = k as f32 * 2.1 + seed as f32 * 0.7;
        let ox = (a.cos() * 0.22) + (hash2(seed, k, 191) - 0.5) * 0.2;
        let oz = (a.sin() * 0.22) + (hash2(seed, k, 192) - 0.5) * 0.2;
        mb.cone(V3::new(x + ox, h - 0.05, z + oz), 0.10 + hash2(seed, k, 193) * 0.06, 0.55 + hash2(seed, k, 194) * 0.5, 4, col);
    }
}

/// Build the terrain and static props for one 64m chunk.
pub fn build_chunk(cx: i32, cz: i32) -> MeshData {
    const TC: usize = 16; // terrain cells per chunk (4 m grid) for smoother hills
    let mut mb = MeshBuilder::new();
    let step = CHUNK / TC as f32;
    let sstep = CHUNK / CELLS as f32;
    let x0 = cx as f32 * CHUNK;
    let z0 = cz as f32 * CHUNK;
    let n = TC + 1;
    let mut hs = [[0.0f32; TC + 1]; TC + 1];
    for j in 0..n {
        for i in 0..n {
            hs[j][i] = height_at(x0 + i as f32 * step, z0 + j as f32 * step);
        }
    }
    let mut norms = [[V3::UP; TC + 1]; TC + 1];
    let mut cols = [[[0.0f32; 4]; TC + 1]; TC + 1];
    for j in 0..n {
        for i in 0..n {
            let il = i.saturating_sub(1);
            let ir = (i + 1).min(TC);
            let jl = j.saturating_sub(1);
            let jr = (j + 1).min(TC);
            let dx = (hs[j][ir] - hs[j][il]) / ((ir - il) as f32 * step);
            let dz = (hs[jr][i] - hs[jl][i]) / ((jr - jl) as f32 * step);
            let nrm = V3::new(-dx, 1.0, -dz).norm();
            norms[j][i] = nrm;
            let slope = (dx * dx + dz * dz).sqrt();
            let x = x0 + i as f32 * step;
            let z = z0 + j as f32 * step;
            let b = biome_at(x, z, hs[j][i], slope);
            cols[j][i] = terrain_color(b, x, z, hs[j][i], slope);
        }
    }
    // Grid vertices (sharing normals and colors), terrain material.
    mb.set_mat(MAT_TERRAIN);
    for j in 0..n {
        for i in 0..n {
            let p = V3::new(x0 + i as f32 * step, hs[j][i], z0 + j as f32 * step);
            mb.vert(p, norms[j][i], cols[j][i]);
        }
    }
    let row = n as u16;
    for j in 0..TC {
        for i in 0..TC {
            let a = (j * n + i) as u16;
            let b = a + 1;
            let c = a + row;
            let d = c + 1;
            // upward-facing winding for the two triangles
            mb.tri_idx(a, c, b);
            mb.tri_idx(b, c, d);
        }
    }

    mb.set_mat(0.0);
    // Scattered trees and rocks on an 8m jittered grid.
    for j in 0..CELLS {
        for i in 0..CELLS {
            let h1 = hash2(cx * 16 + i as i32, cz * 16 + j as i32, 151);
            let h2 = hash2(cx * 16 + i as i32, cz * 16 + j as i32, 152);
            let h3 = hash2(cx * 16 + i as i32, cz * 16 + j as i32, 153);
            let h4 = hash2(cx * 16 + i as i32, cz * 16 + j as i32, 154);
            let wx = x0 + (i as f32 + 0.12 + 0.76 * h1) * sstep;
            let wz = z0 + (j as f32 + 0.12 + 0.76 * h2) * sstep;
            if site_clear_at(wx, wz, 0.0) {
                continue;
            }
            // Skills clear trees, rocks, flowers and grass inside the blast mark.
            if deform_mark(wx, wz).is_some() {
                continue;
            }
            let h = height_at(wx, wz);
            if h < 2.2 {
                continue;
            }
            let e = 1.5;
            let sx = (height_at(wx + e, wz) - height_at(wx - e, wz)) / (2.0 * e);
            let sz = (height_at(wx, wz + e) - height_at(wx, wz - e)) / (2.0 * e);
            let slope = (sx * sx + sz * sz).sqrt();
            let biome = biome_at(wx, wz, h, slope);
            let forest_p = match biome {
                Biome::Forest => 0.80,
                Biome::Blossom => 0.46,
                Biome::Meadow => 0.28,
                Biome::Highland => 0.20,
                Biome::Steppe => 0.05,
                Biome::Snow => 0.09,
                Biome::Beach => 0.0,
            };
            if slope < 0.62 && h3 < forest_p {
                add_tree(&mut mb, wx, wz, h - 0.15, biome, h4, (cx.wrapping_mul(73856093) ^ cz.wrapping_mul(19349663) ^ (i * 31 + j * 17) as i32));
            } else if slope < 0.8 && h3 > 0.90 && h3 < 0.955 {
                // boulder cluster: one big rock with two smaller stones and a snow cap in the snow
                let rr = 0.5 + h4 * 1.1;
                let snow = biome == Biome::Snow;
                let rock = if snow { rgba(0x9AA0A8, 1.0) } else { rgba(0x827E77, 1.0) };
                let rock_dark = shade(if snow { rgba(0x7F858D, 1.0) } else { rgba(0x625E59, 1.0) }, 1.0);
                mb.set_mat(MAT_ROCK);
                mb.ellipsoid(V3::new(wx, h + rr * 0.32, wz), V3::new(rr * 1.06, rr * 0.70, rr * 1.14), 6, 4, rock, h4 * 6.0);
                for k in 0..2 {
                    let a = h4 * 9.0 + k as f32 * 2.5;
                    let d = rr * (1.15 + 0.42 * k as f32);
                    let x2 = wx + a.cos() * d;
                    let z2 = wz + a.sin() * d;
                    let h2 = height_at(x2, z2);
                    let r2 = rr * (0.48 - 0.14 * k as f32);
                    mb.ellipsoid(V3::new(x2, h2 + r2 * 0.30, z2), V3::new(r2 * 1.1, r2 * 0.75, r2), 5, 3, if k == 0 { rock_dark } else { rock }, a);
                }
                if snow {
                    mb.ellipsoid(V3::new(wx, h + rr * 0.72, wz), V3::new(rr * 0.82, rr * 0.24, rr * 0.90), 6, 3, rgba(0xEEF4FA, 1.0), h4 * 6.0);
                }
                mb.set_mat(0.0);
            } else if biome == Biome::Meadow && h3 > 0.65 && h3 < 0.73 {
                // flower patch (tiny unlit dots)
                let c = if h4 > 0.5 { rgba(0xFFE08A, 1.0) } else { rgba(0xFF9DC2, 1.0) };
                for k in 0..3 {
                    let ox = (hash2(i as i32 * 3 + k, j as i32, 166) - 0.5) * 3.0;
                    let oz = (hash2(i as i32, j as i32 * 3 + k, 167) - 0.5) * 3.0;
                    let hh = height_at(wx + ox, wz + oz);
                    mb.set_mat(MAT_DETAIL);
                    mb.ellipsoid(V3::new(wx + ox, hh + 0.35, wz + oz), V3::splat(0.16), 4, 2, c, 0.0);
                    mb.set_mat(0.0);
                }
            } else if matches!(biome, Biome::Forest | Biome::Meadow | Biome::Blossom) && slope < 0.55 {
                // low undergrowth: grass tufts follow the grass density setting, bushes are rarer.
                let gd = grass_density().clamp(0.0, 1.0);
                let bs = (cx.wrapping_mul(73856093) ^ cz.wrapping_mul(19349663) ^ (i * 31 + j * 17) as i32);
                let tuft = |mb: &mut MeshBuilder, k: i32| {
                    let ox = (hash2(i as i32 * 5 + k, j as i32, 171) - 0.5) * 5.0;
                    let oz = (hash2(i as i32, j as i32 * 5 + k, 172) - 0.5) * 5.0;
                    let hh = height_at(wx + ox, wz + oz);
                    add_grass_tuft(mb, wx + ox, wz + oz, hh - 0.1, bs.wrapping_add(k * 101));
                };
                let lo = 0.90 - 0.17 * gd;
                if gd > 0.05 && h3 > lo && h3 < 0.90 {
                    if h4 > 0.42 {
                        let n = if biome == Biome::Meadow { 4 } else { 3 };
                        for k in 0..n {
                            tuft(&mut mb, k);
                        }
                        mb.set_mat(0.0);
                    } else {
                        let bc = match biome {
                            Biome::Blossom => rgba(0x5E9A3E, 1.0),
                            Biome::Meadow => rgba(0x4E8A32, 1.0),
                            _ => rgba(0x2F7030, 1.0),
                        };
                        add_bush(&mut mb, wx, wz, h - 0.12, bc, 0.55 + h4 * 0.65, bs);
                    }
                } else if biome == Biome::Meadow && gd > 0.05 && h3 > 0.30 && h3 < 0.30 + 0.30 * gd {
                    // open meadow: a few scattered tufts so the plains are not bare
                    tuft(&mut mb, 0);
                    tuft(&mut mb, 1);
                    mb.set_mat(0.0);
                }
            }
        }
    }

    // Landmarks whose centre sits in this chunk.
    let midx = x0 + CHUNK * 0.5;
    let midz = z0 + CHUNK * 0.5;
    for s in sites_near(midx, midz, 380.0) {
        if s.x >= x0 && s.x < x0 + CHUNK && s.z >= z0 && s.z < z0 + CHUNK {
            add_site_landmark(&mut mb, &s);
        }
    }
    mb.finish()
}

/// Add nearby floating islands to a non-indexed dynamic batch.
pub fn add_sky_isles(out: &mut Vec<crate::mesh::WorldVertex>, x: f32, z: f32, radius_cells: i32) {
    const CELL: f32 = 384.0;
    let scx = (x / CELL).floor() as i32;
    let scz = (z / CELL).floor() as i32;
    let mut mb = MeshBuilder::new();
    for a in (scx - radius_cells)..=(scx + radius_cells) {
        for b in (scz - radius_cells)..=(scz + radius_cells) {
            let h = hash2(a, b, 9001);
            if h > isles_density() {
                continue;
            }
            let ix = (a as f32 + 0.2 + hash2(a, b, 9002) * 0.6) * CELL;
            let iz = (b as f32 + 0.2 + hash2(a, b, 9003) * 0.6) * CELL;
            let iy = 150.0 + hash2(a, b, 9004) * 120.0;
            let r = 26.0 + hash2(a, b, 9005) * 30.0;
            if ((ix - x).powi(2) + (iz - z).powi(2)).sqrt() > 1100.0 {
                continue;
            }
            let rock = rgba(0x93867A, 1.0);
            let rock_mid = rgba(0x746860, 1.0);
            let rock_dark = rgba(0x51473F, 1.0);
            let grass = rgba(0x629E48, 1.0);
            let grass2 = rgba(0x84BC5C, 1.0);
            let leaf = rgba(0x2F7A3E, 1.0);
            let leaf2 = rgba(0x4E9B50, 1.0);
            // domed rocky island body with layered strata underneath
            mb.set_mat(MAT_ROCK);
            mb.ellipsoid(V3::new(ix, iy, iz), V3::new(r, r * 0.30, r), 12, 5, rock, 0.0);
            mb.ellipsoid(V3::new(ix, iy - r * 0.24, iz), V3::new(r * 0.86, r * 0.30, r * 0.86), 10, 4, rock_mid, 0.0);
            mb.ellipsoid(V3::new(ix, iy - r * 0.50, iz), V3::new(r * 0.60, r * 0.30, r * 0.60), 9, 3, rock_dark, 0.0);
            // grassy cap and a few soft mounds
            mb.set_mat(MAT_TERRAIN);
            mb.ellipsoid(V3::new(ix, iy + r * 0.16, iz), V3::new(r * 0.99, r * 0.13, r * 0.99), 12, 3, grass, 0.0);
            for k in 0..5 {
                let ang = k as f32 * 1.26 + hash2(a * 7, b * 11 + k, 9010) * 1.5;
                let d = (0.15 + 0.60 * hash2(a * 5 + k, b, 9011)) * r;
                mb.ellipsoid(
                    V3::new(ix + ang.cos() * d, iy + r * 0.22, iz + ang.sin() * d),
                    V3::new(r * (0.18 + 0.14 * hash2(k, a, 9013)), r * 0.10, r * (0.18 + 0.12 * hash2(k, b, 9014))),
                    7,
                    3,
                    grass2,
                    ang,
                );
            }
            // hanging rock spires of different lengths, like the original island roots
            mb.set_mat(MAT_ROCK);
            for k in 0..8 {
                let ang = k as f32 * 0.898 + hash2(a * 13 + k, b * 17, 9020) * 0.9;
                let d = (0.10 + 0.64 * hash2(a * 11 + k, b * 7 + 1, 9021)) * r;
                let len = (0.55 + 1.45 * hash2(a * 5 + k, b * 3 + 2, 9022)) * r;
                let rad = r * (0.07 + 0.10 * hash2(a * 3 + k, b * 11 + 3, 9023));
                let px = ix + ang.cos() * d;
                let pz = iz + ang.sin() * d;
                let py = iy - r * (0.26 + (1.0 - d / r) * 0.34);
                mb.cone(V3::new(px, py, pz), rad, -len, 6, if k % 2 == 0 { rock_dark } else { rock_mid });
            }
            // a small copse of trees on top
            mb.set_mat(MAT_LEAF);
            for k in 0..6 {
                let ang = k as f32 * 1.05 + hash2(a * 3 + k, b * 5, 9016) * 2.2;
                let d = (0.18 + 0.60 * hash2(a * 9 + k, b, 9017)) * r;
                let px = ix + ang.cos() * d;
                let pz = iz + ang.sin() * d;
                let py = iy + r * 0.28;
                let th = 7.0 + hash2(k, a + b, 9012) * 9.0;
                mb.cone(V3::new(px, py, pz), 3.2 + th * 0.16, th, 6, leaf);
                mb.cone(V3::new(px, py + th * 0.45, pz), 2.2 + th * 0.10, th * 0.75, 6, leaf2);
            }
            // glowing crystals underneath (waterfalls are additive strips, see add_waterfalls)
            mb.set_mat(MAT_EMISSIVE);
            for k in 0..2 {
                let ang = k as f32 * 2.6 + hash2(a, b, 9031) * 3.0;
                let d = r * (0.25 + 0.25 * k as f32);
                mb.ellipsoid(V3::new(ix + ang.cos() * d, iy - r * (0.72 + 0.2 * k as f32), iz + ang.sin() * d), V3::splat(2.0), 6, 3, rgba(0x8FE9FF, 1.0), 0.0);
            }
        }
    }
    mb.finish().append_to(out);
}

/// Additive waterfall ribbons for nearby sky islands (MAT_WATERFALL strips, camera-facing).
/// The shader scrolls bright streaks down the strip; the quad columns carry U 0..1 and V 0..1.
pub fn add_waterfalls(out: &mut Vec<crate::mesh::WorldVertex>, cam_right: V3, x: f32, z: f32, radius_cells: i32) {
    const CELL: f32 = 384.0;
    let scx = (x / CELL).floor() as i32;
    let scz = (z / CELL).floor() as i32;
    for a in (scx - radius_cells)..=(scx + radius_cells) {
        for b in (scz - radius_cells)..=(scz + radius_cells) {
            if hash2(a, b, 9001) > isles_density() {
                continue;
            }
            let ix = (a as f32 + 0.2 + hash2(a, b, 9002) * 0.6) * CELL;
            let iz = (b as f32 + 0.2 + hash2(a, b, 9003) * 0.6) * CELL;
            let iy = 150.0 + hash2(a, b, 9004) * 120.0;
            let r = 26.0 + hash2(a, b, 9005) * 30.0;
            if ((ix - x).powi(2) + (iz - z).powi(2)).sqrt() > 460.0 {
                continue;
            }
            let wa = hash2(a, b, 9030) * std::f32::consts::TAU;
            let out_dir = V3::new(wa.cos(), 0.0, wa.sin());
            let tang = V3::new(-wa.sin(), 0.0, wa.cos());
            let top = V3::new(ix + out_dir.x * r * 0.88, iy - r * 0.02, iz + out_dir.z * r * 0.88);
            let len = r * 1.25;
            let w0 = r * 0.085;
            // Face the camera: drop the tangent part of the camera right vector.
            let mut across = cam_right - tang * cam_right.dot(tang);
            if across.len() < 0.05 {
                across = out_dir;
            }
            across = across.norm();
            let cols = 2usize;
            let rows = 6usize;
            let nrm = out_dir;
            let mut grid = [[V3::ZERO; 4]; 7];
            for j in 0..=rows {
                let v = j as f32 / rows as f32;
                let w = w0 * (1.0 + 1.0 * v);
                let centre = top - V3::new(0.0, len * v, 0.0) + out_dir * (len * 0.22 * v * v) + tang * ((v * 5.0 + a as f32).sin() * w0 * 0.25);
                for i in 0..=cols {
                    let u = i as f32 / cols as f32;
                    grid[j][i] = centre + across * ((u - 0.5) * w);
                }
            }
            let col = [1.0, 1.0, 1.0, 1.0];
            for j in 0..rows {
                for i in 0..cols {
                    let u0 = i as f32 / cols as f32;
                    let u1 = (i + 1) as f32 / cols as f32;
                    let v0 = j as f32 / rows as f32;
                    let v1 = (j + 1) as f32 / rows as f32;
                    let p00 = grid[j][i];
                    let p10 = grid[j][i + 1];
                    let p11 = grid[j + 1][i + 1];
                    let p01 = grid[j + 1][i];
                    out.push(crate::mesh::WorldVertex::special(p00, nrm, col, MAT_WATERFALL, u0, v0));
                    out.push(crate::mesh::WorldVertex::special(p10, nrm, col, MAT_WATERFALL, u1, v0));
                    out.push(crate::mesh::WorldVertex::special(p11, nrm, col, MAT_WATERFALL, u1, v1));
                    out.push(crate::mesh::WorldVertex::special(p00, nrm, col, MAT_WATERFALL, u0, v0));
                    out.push(crate::mesh::WorldVertex::special(p11, nrm, col, MAT_WATERFALL, u1, v1));
                    out.push(crate::mesh::WorldVertex::special(p01, nrm, col, MAT_WATERFALL, u0, v1));
                }
            }
        }
    }
}

/// Ground height on a nearby sky island, if the (x,z) footprint contains one and
/// `y_hint` is within landing range. Mirrors the HTML `islandGround`.
pub fn sky_isle_ground(x: f32, z: f32, y_hint: f32) -> Option<f32> {
    if y_hint < 50.0 {
        return None;
    }
    const CELL: f32 = 384.0;
    let scx = (x / CELL).floor() as i32;
    let scz = (z / CELL).floor() as i32;
    let mut best: Option<f32> = None;
    for a in (scx - 1)..=(scx + 1) {
        for b in (scz - 1)..=(scz + 1) {
            let h = hash2(a, b, 9001);
            if h > isles_density() {
                continue;
            }
            let ix = (a as f32 + 0.2 + hash2(a, b, 9002) * 0.6) * CELL;
            let iz = (b as f32 + 0.2 + hash2(a, b, 9003) * 0.6) * CELL;
            let iy = 150.0 + hash2(a, b, 9004) * 120.0;
            let r = 26.0 + hash2(a, b, 9005) * 30.0;
            let dx = x - ix;
            let dz = z - iz;
            if dx.abs() > r * 1.3 || dz.abs() > r * 1.3 {
                continue;
            }
            let rr = (dx * dx + dz * dz).sqrt();
            if rr > r * 0.9 {
                continue;
            }
            let top = iy + r * 0.38;
            if y_hint >= top - 2.2 && y_hint <= top + 60.0 {
                best = Some(top);
                break;
            }
        }
        if best.is_some() {
            break;
        }
    }
    best
}

/// Underside/top span of a sky island at (x,z), if inside its footprint.
/// Returns (under, top) or None. Mirrors the HTML `islandSpan`.
pub fn sky_isle_span(x: f32, z: f32, y: f32) -> Option<(f32, f32)> {
    if y < 50.0 {
        return None;
    }
    const CELL: f32 = 384.0;
    let scx = (x / CELL).floor() as i32;
    let scz = (z / CELL).floor() as i32;
    for a in (scx - 1)..=(scx + 1) {
        for b in (scz - 1)..=(scz + 1) {
            let h = hash2(a, b, 9001);
            if h > isles_density() {
                continue;
            }
            let ix = (a as f32 + 0.2 + hash2(a, b, 9002) * 0.6) * CELL;
            let iz = (b as f32 + 0.2 + hash2(a, b, 9003) * 0.6) * CELL;
            let iy = 150.0 + hash2(a, b, 9004) * 120.0;
            let r = 26.0 + hash2(a, b, 9005) * 30.0;
            let dx = x - ix;
            let dz = z - iz;
            let rr = (dx * dx + dz * dz).sqrt();
            if rr > r * 0.9 {
                continue;
            }
            let top = iy + r * 0.38;
            let under = iy - r * 0.42;
            if y < top + 0.5 && y > under - 3.0 {
                return Some((under, top));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// World-space dressing helpers used by the renderer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SkyPalette {
    pub top: [f32; 3],
    pub horizon: [f32; 3],
    pub fog: [f32; 3],
    pub sun_dir: V3,
    pub sun_color: [f32; 3],
    pub ambient: [f32; 3],
    pub star_alpha: f32,
}

/// Sky, fog and light colors for a time of day in 0..1 (0 = midnight, 0.5 = noon).
pub fn sky_palette(tod: f32) -> SkyPalette {
    let t = tod.rem_euclid(1.0);
    let keys = [
        (0.0f32, [0.010, 0.018, 0.060], [0.040, 0.055, 0.130], [0.075, 0.100, 0.210], 0.20, 1.0),
        (0.20, [0.035, 0.055, 0.140], [0.300, 0.210, 0.340], [0.400, 0.310, 0.420], 0.45, 0.55),
        (0.27, [0.200, 0.330, 0.620], [0.980, 0.640, 0.520], [0.900, 0.640, 0.560], 0.92, 0.0),
        (0.36, [0.180, 0.450, 0.850], [0.720, 0.860, 0.970], [0.760, 0.870, 0.950], 1.0, 0.0),
        (0.50, [0.130, 0.420, 0.880], [0.700, 0.870, 0.980], [0.760, 0.890, 0.970], 1.0, 0.0),
        (0.66, [0.230, 0.380, 0.740], [0.960, 0.740, 0.640], [0.900, 0.720, 0.650], 0.95, 0.0),
        (0.74, [0.260, 0.270, 0.560], [0.980, 0.580, 0.520], [0.820, 0.580, 0.600], 0.85, 0.08),
        (0.82, [0.050, 0.075, 0.200], [0.300, 0.250, 0.420], [0.300, 0.260, 0.430], 0.40, 0.50),
        (1.0, [0.010, 0.018, 0.060], [0.040, 0.055, 0.130], [0.075, 0.100, 0.210], 0.20, 1.0),
    ];
    let mut a = keys[0];
    let mut b = keys[keys.len() - 1];
    for w in keys.windows(2) {
        if t >= w[0].0 && t <= w[1].0 {
            a = w[0];
            b = w[1];
            break;
        }
    }
    let f = if (b.0 - a.0).abs() < 0.0001 { 0.0 } else { (t - a.0) / (b.0 - a.0) };
    let mix3 = |x: [f32; 3], y: [f32; 3]| -> [f32; 3] {
        [lerp(x[0], y[0], f), lerp(x[1], y[1], f), lerp(x[2], y[2], f)]
    };
    let top = mix3(a.1, b.1);
    let horizon = mix3(a.2, b.2);
    let fog = mix3(a.3, b.3);
    let sun_strength = lerp(a.4, b.4, f);
    let star_alpha = lerp(a.5, b.5, f);
    // The sun rises at 0.25 and sets at 0.75.
    let ang = (t - 0.25) * std::f32::consts::TAU;
    let sy = ang.sin();
    let sx = ang.cos();
    let sun_dir = V3::new(sx * 0.75, sy, 0.42).norm();
    let warm = smoothstep(-0.15, 0.12, sy) * (1.0 - smoothstep(0.22, 0.55, sy));
    let sun_color = [
        sun_strength * lerp(1.0, 1.12, warm),
        sun_strength * lerp(0.98, 0.82, warm),
        sun_strength * lerp(0.90, 0.58, warm),
    ];
    let amb_lum = 0.34 + 0.34 * (sun_strength.clamp(0.15, 1.0) - 0.15) / 0.85;
    let ambient = [
        amb_lum * lerp(0.70, 1.0, sun_strength),
        amb_lum * lerp(0.78, 1.0, sun_strength),
        amb_lum * lerp(1.10, 1.0, sun_strength),
    ];
    SkyPalette {
        top,
        horizon,
        fog,
        sun_dir,
        sun_color,
        ambient,
        star_alpha,
    }
}
