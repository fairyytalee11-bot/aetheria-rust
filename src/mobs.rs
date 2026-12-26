//! Wildlife: the HTML SPECIES registry (44 species) and the state of each wild mob.

use crate::math::{ang_diff, clamp, damp, damp_ang, V3};

pub const LAND: u8 = 0;
pub const AIR: u8 = 1;
pub const WATER: u8 = 2;

pub const PASSIVE: u8 = 0;
pub const SKIT: u8 = 1;
pub const AGGRO: u8 = 2;

/// Mob state codes, from the HTML updateMob function.
pub const ST_WANDER: u8 = 0;
pub const ST_CHASE: u8 = 1;
pub const ST_FLEE: u8 = 2;

const fn hx(h: u32) -> [f32; 3] {
    [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}

#[derive(Clone, Copy)]
pub struct Species {
    pub name: &'static str,
    pub plan: &'static str,
    pub dom: u8,
    pub size: f32,
    pub c1: [f32; 3],
    pub c2: [f32; 3],
    pub hp: f32,
    pub spd: f32,
    pub beh: u8,
    pub ears: u8,
    pub tail: f32,
    pub horn: u8,
    pub tusk: bool,
    pub fat: bool,
    pub fluff: bool,
    pub long: bool,
    pub lizard: bool,
    pub beak: bool,
    pub glide: bool,
    pub owl: bool,
    pub school: bool,
    pub glow: bool,
    pub squid: bool,
    pub swim: bool,
    pub small: bool,
}

impl Species {
    const fn new(name: &'static str, plan: &'static str, dom: u8, size: f32, c1: u32, c2: u32, hp: f32, spd: f32, beh: u8) -> Self {
        Self {
            name,
            plan,
            dom,
            size,
            c1: hx(c1),
            c2: hx(c2),
            hp,
            spd,
            beh,
            ears: 0,
            tail: 0.0,
            horn: 0,
            tusk: false,
            fat: false,
            fluff: false,
            long: false,
            lizard: false,
            beak: false,
            glide: false,
            owl: false,
            school: false,
            glow: false,
            squid: false,
            swim: false,
            small: false,
        }
    }
    const fn ears(mut self, v: u8) -> Self {
        self.ears = v;
        self
    }
    const fn tail(mut self, v: f32) -> Self {
        self.tail = v;
        self
    }
    const fn horn(mut self, v: u8) -> Self {
        self.horn = v;
        self
    }
    const fn tusk(mut self) -> Self {
        self.tusk = true;
        self
    }
    const fn fat(mut self) -> Self {
        self.fat = true;
        self
    }
    const fn fluff(mut self) -> Self {
        self.fluff = true;
        self
    }
    const fn long(mut self) -> Self {
        self.long = true;
        self
    }
    const fn lizard(mut self) -> Self {
        self.lizard = true;
        self
    }
    const fn beak(mut self) -> Self {
        self.beak = true;
        self
    }
    const fn glide(mut self) -> Self {
        self.glide = true;
        self
    }
    const fn owl(mut self) -> Self {
        self.owl = true;
        self
    }
    const fn school(mut self) -> Self {
        self.school = true;
        self
    }
    const fn glow(mut self) -> Self {
        self.glow = true;
        self
    }
    const fn squid(mut self) -> Self {
        self.squid = true;
        self
    }
    const fn swim(mut self) -> Self {
        self.swim = true;
        self
    }
    const fn small(mut self) -> Self {
        self.small = true;
        self
    }
}

use Species as S;

/// The HTML SPECIES table: 44 species. Land, air and water domains.
pub const SPECIES: [Species; 44] = [
    // land
    S::new("Meadow Hare", "quad", LAND, 0.55, 0xC8A878, 0xF4ECD8, 12.0, 5.0, SKIT).ears(2).tail(0.15),
    S::new("Red Fox", "quad", LAND, 0.8, 0xD86A22, 0xF8F0E0, 22.0, 5.0, SKIT).ears(1).tail(0.6),
    S::new("Dapple Deer", "quad", LAND, 1.35, 0xA8743C, 0xE8D4B0, 40.0, 5.5, SKIT).ears(1).tail(0.1).long().horn(1),
    S::new("Wild Boar", "quad", LAND, 1.0, 0x5A4030, 0x2A1C14, 55.0, 5.0, AGGRO).tail(0.1).tusk(),
    S::new("Gray Wolf", "quad", LAND, 1.05, 0x7A7A82, 0xCFCFD6, 48.0, 6.5, AGGRO).ears(1).tail(0.7),
    S::new("Black Bear", "quad", LAND, 1.6, 0x2A2220, 0x6A5A4A, 140.0, 4.2, AGGRO).ears(0).tail(0.05).fat(),
    S::new("Woolly Sheep", "quad", LAND, 0.9, 0xF0EDE4, 0x3A3028, 26.0, 2.5, PASSIVE).fluff(),
    S::new("Mountain Goat", "quad", LAND, 1.0, 0xE8E4DC, 0x6A6258, 34.0, 4.5, SKIT).horn(2).ears(1),
    S::new("Steppe Antelope", "quad", LAND, 1.2, 0xC89A50, 0xF4E4C0, 30.0, 8.0, SKIT).horn(3).long().ears(1),
    S::new("Moss Turtle", "turtle", LAND, 0.7, 0x5A8A3A, 0x8AA860, 40.0, 1.2, PASSIVE),
    S::new("Pond Frog", "frog", LAND, 0.45, 0x4AA04A, 0xD8E870, 10.0, 3.0, SKIT),
    S::new("Green Slime", "slime", LAND, 0.8, 0x58D868, 0xC8FFD0, 30.0, 1.6, AGGRO),
    S::new("Frost Slime", "slime", LAND, 0.9, 0x68B8F0, 0xE8F8FF, 36.0, 1.6, AGGRO),
    S::new("Armored Beetle", "beetle", LAND, 0.7, 0x3A5A8A, 0x8AC8F8, 50.0, 2.8, AGGRO),
    S::new("Dung Scarab", "beetle", LAND, 0.5, 0x2A2A30, 0xD8A030, 20.0, 3.2, PASSIVE),
    S::new("Dune Scorpion", "scorpion", LAND, 0.85, 0xB8842A, 0x4A2A10, 60.0, 4.5, AGGRO),
    S::new("Shore Crab", "crab", LAND, 0.5, 0xE0583A, 0xF8C8A8, 16.0, 3.5, SKIT),
    S::new("Rock Lizard", "quad", LAND, 0.8, 0x6A8A4A, 0xC8D890, 26.0, 5.0, SKIT).lizard().tail(1.1),
    S::new("Stonehorn", "quad", LAND, 2.0, 0x7A7468, 0xB8B0A0, 220.0, 3.6, AGGRO).horn(4).fat().tail(0.2),
    S::new("Moss Ram", "quad", LAND, 1.1, 0x8A9A6A, 0xE8E0C0, 60.0, 4.0, AGGRO).horn(5).fluff(),
    // air
    S::new("Songbird", "bird", AIR, 0.35, 0xE8C040, 0xF8F0C0, 6.0, 9.0, SKIT).small(),
    S::new("Red Hawk", "bird", AIR, 0.9, 0x8A4A2A, 0xF0E0C0, 30.0, 11.0, SKIT).beak().glide(),
    S::new("River Crane", "bird", AIR, 1.1, 0xF4F4F4, 0x2A2A30, 24.0, 8.0, SKIT).long().glide(),
    S::new("Night Crow", "bird", AIR, 0.6, 0x1C1C28, 0x4A4A6A, 14.0, 10.0, SKIT),
    S::new("Horned Owl", "bird", AIR, 0.8, 0xA08A68, 0xF0E8D8, 24.0, 7.0, SKIT).owl(),
    S::new("Cave Bat", "bat", AIR, 0.55, 0x3A2A4A, 0x8A6AAA, 16.0, 10.0, AGGRO),
    S::new("Sunwing Butterfly", "butterfly", AIR, 0.5, 0xFF8A2A, 0xFFE060, 4.0, 3.0, PASSIVE),
    S::new("Jewel Dragonfly", "dragonfly", AIR, 0.45, 0x30C8C8, 0xA8FFF0, 5.0, 7.0, PASSIVE),
    S::new("Ember Firefly", "wisp", AIR, 0.28, 0xFFC040, 0xFFF0A0, 4.0, 2.0, PASSIVE),
    S::new("Cloud Whale", "whale", AIR, 7.0, 0xA8B8D8, 0xF0F4FF, 500.0, 2.8, PASSIVE).glide(),
    S::new("Wyvernling", "wyvern", AIR, 1.6, 0xB83A3A, 0xF0C060, 90.0, 9.0, AGGRO),
    S::new("Sky Manta", "ray", AIR, 3.0, 0x6A8AC8, 0xE0EAFF, 80.0, 4.0, PASSIVE).glide(),
    S::new("Cloud Jelly", "jelly", AIR, 1.4, 0xC8A8FF, 0xF0E0FF, 20.0, 1.2, PASSIVE),
    S::new("Seagull", "bird", AIR, 0.6, 0xF4F4F4, 0x8A98A8, 10.0, 9.0, SKIT).glide().beak(),
    // water
    S::new("Silver Minnow", "fish", WATER, 0.3, 0xC8D8E8, 0xF4F8FF, 3.0, 5.0, SKIT).school(),
    S::new("River Carp", "fish", WATER, 0.8, 0xE87A2A, 0xFFF0D0, 14.0, 3.0, PASSIVE),
    S::new("Glow Fish", "fish", WATER, 0.5, 0x30E0C8, 0xA8FFF0, 8.0, 3.0, PASSIVE).glow(),
    S::new("Sharp Pike", "fish", WATER, 1.1, 0x4A7A5A, 0xC8D8A8, 40.0, 6.0, AGGRO).long(),
    S::new("Moon Jellyfish", "jelly", WATER, 1.0, 0xA8C8FF, 0xE8F4FF, 14.0, 1.0, PASSIVE).glow(),
    S::new("River Eel", "snake", WATER, 1.4, 0x3A5A3A, 0xC8E8A0, 30.0, 3.5, AGGRO),
    S::new("Marsh Snake", "snake", WATER, 0.9, 0x7A8A3A, 0xE8D850, 22.0, 3.0, SKIT),
    S::new("Reef Manta", "ray", WATER, 2.4, 0x2A4A7A, 0xD8E8F8, 70.0, 3.5, PASSIVE),
    S::new("Sea Turtle", "turtle", WATER, 1.3, 0x4A8A6A, 0xD8D8A0, 60.0, 2.0, PASSIVE).swim(),
    S::new("Lantern Squid", "jelly", WATER, 1.2, 0xFF6A9A, 0xFFD0E0, 26.0, 2.2, PASSIVE).glow().squid(),
];

pub const SPECIES_N: usize = SPECIES.len();

#[derive(Clone, Debug)]
pub struct Mob {
    pub si: usize,
    pub pos: V3,
    pub vel: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub alive: bool,
    pub st: u8,
    pub phase: f32,
    pub wt: f32,
    pub tgt_yaw: f32,
    pub idle: bool,
    pub hit_t: f32,
    pub stun: f32,
    pub cd: f32,
    pub flee: f32,
    pub death_t: f32,
    pub alt: f32,
    pub orb: f32,
    pub scale: f32,
    pub rad: f32,
    pub xp: i32,
    pub loot: u8,
    pub seed: i32,
}

impl Mob {
    pub fn sp(&self) -> &'static Species {
        &SPECIES[self.si]
    }
}

/// Weighted species pick, ported from the HTML pickSpecies function.
pub fn pick_species(x: f32, z: f32, h: f32, bi: crate::world::Biome, roll: f32) -> Option<usize> {
    use crate::world::Biome as B;
    let mut w = [0.0f32; SPECIES_N];
    if h < -2.2 {
        for i in 0..SPECIES_N {
            if SPECIES[i].dom == WATER {
                w[i] = if SPECIES[i].size < 1.0 { 3.0 } else { 1.2 };
            }
        }
    } else if h < 0.6 {
        for i in 0..SPECIES_N {
            let n = SPECIES[i].name;
            if matches!(n, "Shore Crab" | "Pond Frog" | "Seagull" | "River Crane" | "Marsh Snake") {
                w[i] = 3.0;
            }
        }
    } else {
        for i in 0..SPECIES_N {
            let s = &SPECIES[i];
            if s.dom == WATER {
                continue;
            }
            let n = s.name;
            let mut k = 1.0f32;
            if s.dom == AIR {
                k = if s.size > 3.0 { 0.15 } else { 1.4 };
            }
            let boost = match bi {
                B::Forest => contains_any(n, &["Boar", "Wolf", "Bear", "Deer", "Fox", "Owl", "Crow", "Bat", "Moss Ram", "Hare"]).then_some(3.0),
                B::Meadow => contains_any(n, &["Hare", "Fox", "Deer", "Sheep", "Butterfly", "Dragonfly", "Songbird", "Firefly", "Hawk", "Green Slime", "Turtle", "Frog"]).then_some(3.0),
                B::Blossom => contains_any(n, &["Butterfly", "Deer", "Songbird", "Firefly", "Hare", "Dragonfly"]).then_some(4.0),
                B::Steppe => contains_any(n, &["Antelope", "Scorpion", "Scarab", "Lizard", "Hawk", "Wolf", "Stonehorn"]).then_some(4.0),
                B::Highland => contains_any(n, &["Goat", "Stonehorn", "Frost", "Wyvern", "Hawk", "Bear", "Ram"]).then_some(4.0),
                B::Snow => contains_any(n, &["Frost", "Goat", "Wolf", "Wyvern"]).then_some(5.0),
                B::Beach => contains_any(n, &["Crab", "Seagull", "Turtle", "Scorpion"]).then_some(4.0),
            };
            if let Some(b) = boost {
                k *= b;
            }
            if n == "Armored Beetle" && bi != B::Forest {
                k *= 0.6;
            }
            w[i] = k;
        }
    }
    let _ = (x, z);
    let tot: f32 = w.iter().sum();
    if tot <= 0.0 {
        return None;
    }
    let mut r = roll * tot;
    for i in 0..SPECIES_N {
        r -= w[i];
        if r <= 0.0 {
            return Some(i);
        }
    }
    Some(0)
}

fn contains_any(name: &str, pats: &[&str]) -> bool {
    pats.iter().any(|p| name.contains(p))
}

/// Create a mob at a position. `y` is the spawn height.
pub fn spawn(si: usize, x: f32, z: f32, y: f32, rnd: &mut dyn FnMut() -> f32) -> Mob {
    let sp = &SPECIES[si];
    let hp = sp.hp;
    let scale = sp.size * (0.85 + rnd() * 0.3);
    Mob {
        si,
        pos: V3::new(x, y, z),
        vel: V3::ZERO,
        yaw: rnd() * std::f32::consts::TAU,
        pitch: 0.0,
        roll: 0.0,
        hp,
        max_hp: hp,
        alive: true,
        st: ST_WANDER,
        phase: rnd() * 9.0,
        wt: rnd() * 3.0,
        tgt_yaw: rnd() * std::f32::consts::TAU,
        idle: false,
        hit_t: 0.0,
        stun: 0.0,
        cd: 0.0,
        flee: 0.0,
        death_t: 0.0,
        alt: y,
        orb: rnd() * std::f32::consts::TAU,
        scale,
        rad: (sp.size * 0.45).max(0.3),
        xp: (4.0 + hp * 0.25).round() as i32,
        loot: if hp > 80.0 { 3 } else { 1 },
        seed: (rnd() * 1000.0) as i32,
    }
}

/// Move a mob for one step. Ported from the HTML updateMob function.
/// Returns the bite damage to the player when the mob attacks, and the knockback strength.
pub fn step(m: &mut Mob, dt: f32, px: f32, py: f32, pz: f32, player_alive: bool, plvl: i32, rnd: &mut dyn FnMut() -> f32) -> Option<f32> {
    let sp = m.sp();
    let dom = sp.dom;
    let dx = px - m.pos.x;
    let dz = pz - m.pos.z;
    let dist = (dx * dx + dz * dz).sqrt();
    if !m.alive {
        m.death_t += dt;
        m.roll = damp(m.roll, 1.4, 6.0, dt);
        if dom != WATER {
            m.vel.y -= 20.0 * dt;
            m.pos.y += m.vel.y * dt;
            let gh = crate::world::height_at(m.pos.x, m.pos.z).max(0.0);
            if m.pos.y < gh && dom == LAND {
                m.pos.y = gh;
                m.vel.y = 0.0;
            }
        } else {
            m.pos.y = damp(m.pos.y, -0.2, 2.0, dt);
        }
        m.pos.x += m.vel.x * dt;
        m.pos.z += m.vel.z * dt;
        let k = (-3.0 * dt).exp();
        m.vel.x *= k;
        m.vel.z *= k;
        return None;
    }
    m.hit_t = (m.hit_t - dt).max(0.0);
    m.stun = (m.stun - dt).max(0.0);
    m.cd -= dt;
    m.wt -= dt;
    m.phase += dt;
    if dist > 150.0 {
        return None;
    }
    if m.stun > 0.0 {
        m.pos.x += m.vel.x * dt;
        m.pos.z += m.vel.z * dt;
        m.pos.y += m.vel.y * dt;
        let k = (-4.0 * dt).exp();
        m.vel.x *= k;
        m.vel.z *= k;
        if dom == LAND {
            let gh = crate::world::height_at(m.pos.x, m.pos.z);
            if m.pos.y > gh {
                m.vel.y -= 26.0 * dt;
            } else {
                m.pos.y = gh;
                m.vel.y = 0.0;
            }
        }
        return None;
    }
    let mut spd = sp.spd * if m.flee > 0.0 { 1.7 } else { 1.0 };
    let mut want: Option<f32> = None;
    m.flee = (m.flee - dt).max(0.0);
    let aggro_r = if sp.beh == AGGRO && player_alive && !(dom == WATER && py > 1.0) {
        if sp.size > 1.5 { 24.0 } else { 18.0 }
    } else {
        0.0
    };
    let skit = sp.beh == SKIT && dist < 9.0 && player_alive;
    let mut bite: Option<f32> = None;
    if aggro_r > 0.0 && dist < aggro_r {
        m.st = ST_CHASE;
        want = Some(dx.atan2(dz));
        if dist < sp.size * 0.9 + 1.1 && m.cd <= 0.0 {
            m.cd = 1.4;
            bite = Some((sp.hp * 0.12).max(4.0) * (1.0 + 0.02 * plvl as f32));
        }
        if dist < sp.size * 0.8 + 0.5 {
            spd = 0.0;
        }
        if dom == AIR {
            m.alt = damp(m.alt, py + 1.5, 1.5, dt);
        }
    } else if skit || m.flee > 0.0 {
        want = Some((-dx).atan2(-dz));
        m.st = ST_FLEE;
        spd *= 1.5;
    } else {
        m.st = ST_WANDER;
        if m.wt <= 0.0 {
            m.wt = 2.0 + rnd() * 5.0;
            m.tgt_yaw = m.yaw + (rnd() - 0.5) * 2.4;
            m.idle = rnd() < if dom == LAND { 0.35 } else { 0.05 };
        }
        want = Some(m.tgt_yaw);
        if m.idle {
            spd = 0.0;
        }
        if sp.glide || (dom == AIR && sp.size > 2.0) {
            m.orb += dt * 0.1;
            want = Some(m.orb);
        }
    }
    if let Some(w) = want {
        m.yaw = damp_ang(m.yaw, w, if dom == LAND { 5.0 } else { 3.0 }, dt);
    }
    let mvx = m.yaw.sin() * spd;
    let mvz = m.yaw.cos() * spd;
    let nx = m.pos.x + mvx * dt;
    let nz = m.pos.z + mvz * dt;
    let nh = crate::world::height_at(nx, nz);
    if dom == LAND {
        if nh < 0.5 && m.st != ST_CHASE {
            m.tgt_yaw = m.yaw + std::f32::consts::PI * (0.6 + rnd() * 0.5);
            m.yaw += 0.1;
        } else if (nh - m.pos.y).abs() < 2.2 && !crate::world::site_clear_at(nx, nz, m.rad) {
            m.pos.x = nx;
            m.pos.z = nz;
        } else {
            m.tgt_yaw = m.yaw + 1.5;
        }
        m.pos.x += m.vel.x * dt;
        m.pos.z += m.vel.z * dt;
        let k = (-4.0 * dt).exp();
        m.vel.x *= k;
        m.vel.z *= k;
        let gh = crate::world::height_at(m.pos.x, m.pos.z).max(0.0);
        if m.pos.y > gh + 0.05 || m.vel.y > 0.0 {
            m.vel.y -= 26.0 * dt;
            m.pos.y += m.vel.y * dt;
            if m.pos.y < gh {
                m.pos.y = gh;
                m.vel.y = 0.0;
            }
        } else {
            m.pos.y = damp(m.pos.y, gh, 14.0, dt);
        }
        m.pitch = (m.phase * (spd * 2.2 + 1.0)).sin() * 0.06 * if spd > 0.0 { 1.0 } else { 0.0 };
    } else if dom == AIR {
        m.pos.x = nx + m.vel.x * dt;
        m.pos.z = nz + m.vel.z * dt;
        let k = (-2.0 * dt).exp();
        m.vel.x *= k;
        m.vel.z *= k;
        let gh = crate::world::height_at(m.pos.x, m.pos.z).max(0.0);
        let ta = (m.alt + (m.phase * 0.7 + m.orb).sin() * 2.5).max(gh + 3.0);
        m.pos.y = damp(m.pos.y, ta, 1.2, dt);
        let wy = want.unwrap_or(m.yaw);
        m.roll = damp(m.roll, -ang_diff(m.yaw, wy) * 0.6, 4.0, dt);
        m.pitch = damp(m.pitch, clamp((ta - m.pos.y) * 0.05, -0.4, 0.4), 3.0, dt);
        if dist > 130.0 && m.st == ST_WANDER {
            m.tgt_yaw = dx.atan2(dz);
        }
    } else {
        if nh < -1.3 {
            m.pos.x = nx;
            m.pos.z = nz;
        } else {
            m.tgt_yaw = m.yaw + std::f32::consts::PI * (0.7 + rnd() * 0.5);
            m.yaw += 0.2;
        }
        m.pos.x += m.vel.x * dt;
        m.pos.z += m.vel.z * dt;
        let k = (-3.0 * dt).exp();
        m.vel.x *= k;
        m.vel.z *= k;
        let gh = crate::world::height_at(m.pos.x, m.pos.z);
        let ty = (-0.6 - (m.phase * 0.5 + m.orb).sin() * 0.6).min(-0.4).clamp(gh + 0.6, -0.45);
        m.pos.y = damp(m.pos.y, ty, 2.0, dt);
        m.roll = damp(m.roll, 0.0, 4.0, dt);
    }
    bite
}
