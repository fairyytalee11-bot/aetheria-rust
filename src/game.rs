//! Core game state, simulation, combat, saving and touch input.

use crate::math::{clamp, damp, damp_ang, lerp, smoothstep, Mat4, V2, V3};
use crate::colossi::{self, Colossus};
use crate::mobs::{self, Mob};
use crate::ui::{self, Btn, UiBatch};
use crate::world::{self, BoxCollider, Site, SkyPalette};

pub const MAXLV: i32 = 40;
/// HTML world setup: world radius and flying-island density.
pub const WORLD_SIZES: [f32; 4] = [1400.0, 2800.0, 5600.0, f32::INFINITY];
pub const WORLD_SIZE_NAMES: [&str; 4] = ["SMALL", "MEDIUM", "BIG", "INFINITE"];
pub const ISLES_NAMES: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];
pub const ISLES_DENSITY: [f32; 3] = [0.42, 0.62, 0.86];
/// World setup names stored in the save file (same strings as the HTML game).
pub const WORLD_SIZE_KEYS: [&str; 4] = ["small", "medium", "big", "infinite"];
pub const ISLES_KEYS: [&str; 3] = ["low", "med", "high"];
/// Title-screen graphics preset (HTML `#sQ`): LOW / MED / HIGH.
pub const QUALITY_NAMES: [&str; 3] = ["LOW", "MED", "HIGH"];
pub const QUALITY_KEYS: [&str; 3] = ["low", "med", "high"];
/// Limits per preset: chunk radius, fog scale, mob cap and particle cap.
/// HIGH uses the HTML values `fogMul: 1.15` and `mobs: 90`. LOW and MED are
/// adapted for the Rust renderer.
pub const QUALITY_CHUNK_RADIUS: [i32; 3] = [3, 4, 5];
pub const QUALITY_FOG_MUL: [f32; 3] = [0.85, 1.0, 1.15];
pub const QUALITY_MOBS: [usize; 3] = [45, 70, 90];
pub const QUALITY_PARTICLES: [usize; 3] = [260, 340, 420];
/// Deep graphics tuning. `render_dist` is the world draw distance in metres (chunk radius and
/// fog end follow it), `lod_dist` is where small foes, wildlife and shadows fade out,
/// `detail_dist` is where flowers and small clutter stop drawing, `grass_dist` is where grass
/// tufts stop drawing and `grass_density` scales how many tufts each chunk holds.
pub const RENDER_DIST_PRESET: [f32; 3] = [192.0, 256.0, 320.0];
pub const RENDER_DIST_MIN: f32 = 128.0;
pub const RENDER_DIST_MAX: f32 = 384.0;
pub const RENDER_DIST_STEP: f32 = 64.0;
pub const LOD_DIST_PRESET: [f32; 3] = [120.0, 160.0, 220.0];
pub const LOD_DIST_MIN: f32 = 40.0;
pub const LOD_DIST_MAX: f32 = 320.0;
pub const LOD_DIST_STEP: f32 = 20.0;
pub const DETAIL_DIST_PRESET: [f32; 3] = [40.0, 60.0, 90.0];
pub const DETAIL_DIST_MIN: f32 = 20.0;
pub const DETAIL_DIST_MAX: f32 = 120.0;
pub const DETAIL_DIST_STEP: f32 = 10.0;
pub const GRASS_DIST_PRESET: [f32; 3] = [40.0, 70.0, 100.0];
pub const GRASS_DIST_MIN: f32 = 10.0;
pub const GRASS_DIST_MAX: f32 = 120.0;
pub const GRASS_DIST_STEP: f32 = 10.0;
pub const GRASS_DENSITY_PRESET: [f32; 3] = [0.5, 0.75, 1.0];
pub const GRASS_DENSITY_MIN: f32 = 0.1;
pub const GRASS_DENSITY_MAX: f32 = 1.0;
pub const GRASS_DENSITY_STEP: f32 = 0.1;
pub const FOG_MIN: f32 = 0.5;
pub const FOG_MAX: f32 = 1.6;
pub const FOG_STEP: f32 = 0.1;
pub const MOBS_MIN: f32 = 20.0;
pub const MOBS_MAX: f32 = 120.0;
pub const MOBS_STEP: f32 = 10.0;
pub const PARTICLE_PCT_MIN: f32 = 20.0;
pub const PARTICLE_PCT_MAX: f32 = 100.0;
pub const PARTICLE_PCT_STEP: f32 = 10.0;
pub const GFX_ROWS: usize = 8;
pub const GFX_LABELS: [&str; GFX_ROWS] = [
    "RENDER DISTANCE",
    "LOD DISTANCE",
    "DETAIL DISTANCE",
    "GRASS DISTANCE",
    "GRASS DENSITY",
    "FOG / MIST",
    "MOB LIMIT",
    "PARTICLES",
];

/// Tuning values for a graphics preset: render, lod, detail, grass dist, grass density,
/// fog scale, mob limit, particle percent.
pub fn preset_tune(q: usize) -> [f32; GFX_ROWS] {
    let q = q.min(2);
    [
        RENDER_DIST_PRESET[q],
        LOD_DIST_PRESET[q],
        DETAIL_DIST_PRESET[q],
        GRASS_DIST_PRESET[q],
        GRASS_DENSITY_PRESET[q],
        QUALITY_FOG_MUL[q],
        QUALITY_MOBS[q] as f32,
        PARTICLE_PCT_MAX,
    ]
}

pub fn clamp_tune(t: [f32; GFX_ROWS]) -> [f32; GFX_ROWS] {
    let fix = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
    [
        fix(t[0], RENDER_DIST_MIN, RENDER_DIST_MAX, RENDER_DIST_PRESET[1]),
        fix(t[1], LOD_DIST_MIN, LOD_DIST_MAX, LOD_DIST_PRESET[1]),
        fix(t[2], DETAIL_DIST_MIN, DETAIL_DIST_MAX, DETAIL_DIST_PRESET[1]),
        fix(t[3], GRASS_DIST_MIN, GRASS_DIST_MAX, GRASS_DIST_PRESET[1]),
        fix(t[4], GRASS_DENSITY_MIN, GRASS_DENSITY_MAX, GRASS_DENSITY_PRESET[1]),
        fix(t[5], FOG_MIN, FOG_MAX, 1.0),
        fix(t[6], MOBS_MIN, MOBS_MAX, QUALITY_MOBS[1] as f32),
        fix(t[7], PARTICLE_PCT_MIN, PARTICLE_PCT_MAX, PARTICLE_PCT_MAX),
    ]
}
/// Title-screen pre-render time (HTML `#sPre`): 5 to 90 s in steps of 5.
pub const PRE_MIN: i32 = 5;
pub const PRE_MAX: i32 = 90;
pub const PRE_STEP: i32 = 5;
pub const DEFAULT_PRE_SECS: i32 = 15;
pub const DEFAULT_QUALITY: usize = 1;
pub const RANKS: [&str; 6] = ["E", "D", "C", "B", "A", "S"];
pub const QUEST_GOAL: u32 = 5;

pub fn rank_idx(lvl: i32) -> usize {
    (((lvl - 1) / 5).clamp(0, 5)) as usize
}
pub fn xp_need(lvl: i32) -> i32 {
    (60 + lvl * 42 + lvl * lvl * 6) as i32
}
pub fn hp_max(lvl: i32) -> f32 {
    (100 + (lvl - 1) * 14) as f32
}
pub fn mp_max(lvl: i32) -> f32 {
    (60 + (lvl - 1) * 6) as f32
}
pub fn dmg_mul(lvl: i32) -> f32 {
    1.0 + 0.10 * (lvl - 1) as f32 + 0.03 * rank_idx(lvl) as f32
}

#[derive(Clone, Copy)]
pub struct Skill {
    pub id: &'static str,
    pub name: &'static str,
    pub mp: f32,
    pub cd: f32,
    pub dmg: f32,
    pub radius: f32,
    pub knock: f32,
    pub charge: bool,
    pub super_skill: bool,
    pub slow: f32,
    pub desc: &'static str,
}

#[derive(Clone, Copy)]
pub struct Elem {
    pub name: &'static str,
    pub color: [f32; 3],
    pub skills: &'static [Skill],
}

macro_rules! skill {
    ($id:expr, $name:expr, $mp:expr, $cd:expr, $dmg:expr, $radius:expr, $knock:expr, $charge:expr, $superk:expr, $slow:expr, $desc:expr) => {
        Skill { id: $id, name: $name, mp: $mp, cd: $cd, dmg: $dmg, radius: $radius, knock: $knock, charge: $charge, super_skill: $superk, slow: $slow, desc: $desc }
    };
}

// The HTML ELEMENTS registry: 16 skills, per-skill cooldowns, hold-to-charge
// basic skills and level-8 super skills at 70 MP.
pub const ELEMENTS: [Elem; 5] = [
    Elem { name: "FIRE", color: [1.0, 0.36, 0.14], skills: &[
        skill!("meteor", "INFERNO METEOR", 8.0, 1.2, 26.0, 4.0, 8.0, true, false, 0.0, "HOLD TO GROW A FIREBALL, RELEASE TO THROW. BLASTS A CRATER."),
        skill!("nova", "FLAME NOVA", 20.0, 5.0, 30.0, 6.5, 9.0, false, false, 0.0, "A RING OF FIRE BURSTS OUT FROM YOU."),
        skill!("apoc", "METEOR APOCALYPSE", 70.0, 30.0, 60.0, 6.5, 18.0, false, true, 0.0, "SUPER: CALL DOWN A STORM OF METEORS."),
        skill!("doom", "DOOM", 55.0, 25.0, 40.0, 14.0, 8.0, true, false, 0.0, "HOLD, AIM, RELEASE: A BLACK HOLE DEVOURS EVERYTHING NEAR IT."),
    ] },
    Elem { name: "EARTH", color: [0.80, 0.62, 0.38], skills: &[
        skill!("boulder", "TITAN BOULDER", 8.0, 1.5, 30.0, 4.2, 12.0, true, false, 0.0, "HOLD TO GROW A BOULDER, RELEASE TO HURL IT."),
        skill!("spikes", "STONE SPIKES", 24.0, 5.0, 36.0, 5.5, 8.0, false, false, 0.0, "STONE SPIKES ERUPT AHEAD OF YOU."),
        skill!("quake", "WORLD BREAKER", 70.0, 30.0, 64.0, 6.5, 18.0, false, true, 0.0, "SUPER: SPLIT THE GROUND IN A LINE OF QUAKES."),
        skill!("doom", "DOOM", 55.0, 25.0, 40.0, 14.0, 8.0, true, false, 0.0, "HOLD, AIM, RELEASE: A BLACK HOLE DEVOURS EVERYTHING NEAR IT."),
    ] },
    Elem { name: "FROST", color: [0.45, 0.82, 1.0], skills: &[
        skill!("glacier", "GLACIER ORB", 8.0, 1.3, 22.0, 4.2, 4.0, true, false, 3.0, "HOLD TO GROW AN ICE ORB, RELEASE TO THROW IT."),
        skill!("frostnova", "FROST NOVA", 22.0, 6.0, 24.0, 7.5, 4.0, false, false, 5.0, "A FREEZING RING SLOWS EVERY FOE NEAR YOU."),
        skill!("zero", "ABSOLUTE ZERO", 70.0, 30.0, 62.0, 6.5, 8.0, false, true, 6.0, "SUPER: FREEZE THE LAND AROUND YOU."),
        skill!("doom", "DOOM", 55.0, 25.0, 40.0, 14.0, 8.0, true, false, 0.0, "HOLD, AIM, RELEASE: A BLACK HOLE DEVOURS EVERYTHING NEAR IT."),
    ] },
    Elem { name: "STORM", color: [0.70, 0.58, 1.0], skills: &[
        skill!("thunder", "THUNDER SPHERE", 8.0, 1.3, 34.0, 4.0, 6.0, true, false, 0.0, "HOLD TO CHARGE A THUNDER SPHERE, RELEASE TO STRIKE."),
        skill!("cyclone", "CYCLONE", 24.0, 6.0, 28.0, 6.5, 10.0, false, false, 0.0, "A WHIRLING CYCLONE TEARS AT NEARBY FOES."),
        skill!("wrath", "HEAVEN'S WRATH", 70.0, 30.0, 66.0, 6.5, 14.0, false, true, 0.0, "SUPER: CALL LIGHTNING FROM THE SKY."),
        skill!("doom", "DOOM", 55.0, 25.0, 40.0, 14.0, 8.0, true, false, 0.0, "HOLD, AIM, RELEASE: A BLACK HOLE DEVOURS EVERYTHING NEAR IT."),
    ] },
    Elem { name: "STRENGTH", color: [1.0, 0.72, 0.28], skills: &[
        skill!("slam", "POWER SLAM", 18.0, 4.5, 34.0, 8.5, 14.0, false, false, 0.0, "SLAM THE GROUND AND KNOCK BACK ALL NEARBY FOES."),
        skill!("charge", "TITAN CHARGE", 22.0, 6.0, 36.0, 3.8, 16.0, false, false, 0.0, "RUSH FORWARD AND TRAMPLE EVERYTHING IN YOUR PATH."),
        skill!("skyfall", "SKYFALL FIST", 30.0, 9.0, 50.0, 7.5, 18.0, false, false, 0.0, "LEAP AND CRASH DOWN WITH A MASSIVE FIST."),
        skill!("titan", "TITAN CATACLYSM", 70.0, 30.0, 68.0, 6.5, 20.0, false, true, 0.0, "SUPER: SHATTER THE EARTH AROUND YOU."),
        skill!("doom", "DOOM", 55.0, 25.0, 40.0, 14.0, 8.0, true, false, 0.0, "HOLD, AIM, RELEASE: A BLACK HOLE DEVOURS EVERYTHING NEAR IT."),
    ] },
];

/// Global skill slots inside the 16-entry cooldown tables.
pub const SKILL_OFF: [usize; 5] = [0, 4, 8, 12, 16];
pub const SKILL_SLOTS: usize = 21;

pub const ATTACK_NAMES: [&str; 4] = ["JAB", "HOOK", "FINISHER", "SPIN KICK"];
// duration, hit time, damage, range, arc (radians), knockback
pub const ATTACKS: [(f32, f32, f32, f32, f32, f32); 4] = [
    (0.34, 0.12, 11.0, 2.8, 0.95, 4.0),
    (0.36, 0.13, 14.0, 3.0, 1.05, 5.0),
    (0.52, 0.20, 23.0, 3.4, 1.25, 12.0),
    (0.55, 0.20, 19.0, 3.5, 1.55, 10.0),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Playing,
    Paused,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EKind {
    Raider,
    Brute,
    Shaman,
    Wisp,
}

impl EKind {
    pub fn name(self) -> &'static str {
        match self {
            EKind::Raider => "GOBLIN SCOUT",
            EKind::Brute => "GOBLIN BRUTE",
            EKind::Shaman => "GOBLIN SHAMAN",
            EKind::Wisp => "GLOOM WISP",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Attack {
    pub kind: u8,
    pub t: f32,
    pub dur: f32,
    pub hit_t: f32,
    pub hit_done: bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: V3,
    pub vel: V3,
    pub yaw: f32,
    pub on_ground: bool,
    pub fly: bool,
    pub sprint: bool,
    pub hp: f32,
    pub mp: f32,
    pub lvl: i32,
    pub xp: i32,
    pub gold: i32,
    pub pots: i32,
    pub elixir: i32,
    pub kills: i32,
    pub deaths: i32,
    pub el: usize,
    pub skill: usize,
    pub sk_cd: [f32; SKILL_SLOTS],
    pub sk_cd_max: [f32; SKILL_SLOTS],
    pub attack: Option<Attack>,
    pub combo: u8,
    pub combo_start: f32,
    pub combo_reset_at: f32,
    pub dodge_t: f32,
    pub dodge_cd: f32,
    pub dodge_dir: V2,
    pub invuln: f32,
    pub hurt_t: f32,
    pub skill_cd: f32,
    pub skill_cd_max: f32,
    pub potion_cd: f32,
    pub anim_t: f32,
    pub last_hurt_t: f32,
    pub dead_t: f32,
    /// Titan Charge rush window: drives the charging pose, ribbon trail and dust.
    pub rush_t: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            pos: V3::ZERO,
            vel: V3::ZERO,
            yaw: 0.0,
            on_ground: true,
            fly: false,
            sprint: false,
            hp: 100.0,
            mp: 60.0,
            lvl: 1,
            xp: 0,
            gold: 0,
            pots: 0,
            elixir: 0,
            kills: 0,
            deaths: 0,
            el: 0,
            skill: 0,
            sk_cd: [0.0; SKILL_SLOTS],
            sk_cd_max: [1.0; SKILL_SLOTS],
            attack: None,
            combo: 0,
            combo_start: 0.0,
            combo_reset_at: -10.0,
            dodge_t: 0.0,
            dodge_cd: 0.0,
            dodge_dir: V2::default(),
            invuln: 0.0,
            hurt_t: 0.0,
            skill_cd: 0.0,
            skill_cd_max: 4.0,
            potion_cd: 0.0,
            anim_t: 0.0,
            last_hurt_t: -100.0,
            dead_t: 0.0,
            rush_t: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub key: (i32, i32),
    pub kind: EKind,
    pub pos: V3,
    pub home: V2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub lvl: i32,
    pub radius: f32,
    pub height: f32,
    pub speed: f32,
    pub dmg: f32,
    pub xp: i32,
    pub alive: bool,
    pub respawn: f32,
    pub atk_cd: f32,
    pub windup: f32,
    pub attack_range: f32,
    pub hurt_t: f32,
    pub stun_t: f32,
    pub slow_t: f32,
    pub anim: f32,
    pub seed: i32,
    pub chasing: bool,
    pub knock: V2,
    pub wander_t: f32,
    pub wander_ang: f32,
    pub wander_move: bool,
}

/// World-space magic visual: 0 = aura burst, 1 = Doom black hole, 2 = elemental blast pillar,
/// 3 = sky lightning bolt, 4 = stone spikes, 5 = ice crystals, 6 = cyclone funnel,
/// 7 = ring of flame pillars, 8 = ground shock cracks, 9 = sky rift portal.
#[derive(Clone, Debug)]
pub struct MagicFx {
    pub kind: u8,
    pub pos: V3,
    pub t: f32,
    pub life: f32,
    pub color: [f32; 4],
    pub m: f32,
}

/// Pick the terrain mark and blast sound element from a boom color.
pub fn boom_mark(c: [f32; 4]) -> &'static str {
    if c[0] > 0.85 && c[1] < 0.55 {
        "fire"
    } else if c[2] > 0.90 && c[1] > 0.70 && c[0] < 0.60 {
        "frost"
    } else if c[2] > 0.85 && c[0] > 0.60 && c[1] < 0.70 {
        "storm"
    } else {
        "earth"
    }
}

#[derive(Clone, Debug)]
pub struct Boom {
    pub pos: V3,
    pub t: f32,
    pub radius: f32,
    pub dmg: f32,
    pub knock: f32,
    pub slow: f32,
    pub color: [f32; 4],
    pub big: f32,
    /// Cast visual style: 0 rock, 1 fireball, 2 ice orb, 3 thunder ball, 4 golden fist,
    /// 5 instant burst (no falling body), 6 ground fissure.
    pub style: u8,
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub pos: V3,
    pub vel: V3,
    pub life: f32,
    pub dmg: f32,
    pub hostile: bool,
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: V3,
    pub vel: V3,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: [f32; 4],
    pub gravity: f32,
    pub drag: f32,
}

#[derive(Clone, Debug)]
pub struct RingFx {
    pub pos: V3,
    pub radius: f32,
    pub max_radius: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct TrailFx {
    /// World points, newest first.
    pub pts: Vec<V3>,
    pub color: [f32; 4],
    pub width: f32,
    pub limit: usize,
    acc: f32,
}

impl TrailFx {
    pub fn new(color: [f32; 4], width: f32, limit: usize) -> Self {
        TrailFx { pts: Vec::new(), color, width, limit, acc: 0.0 }
    }
    pub fn push(&mut self, p: V3) {
        self.pts.insert(0, p);
        self.pts.truncate(self.limit);
        self.acc = 0.0;
    }
    fn decay(&mut self, dt: f32) {
        self.acc += dt;
        while self.acc > 0.014 && !self.pts.is_empty() {
            self.acc -= 0.014;
            self.pts.pop();
        }
    }
}

#[derive(Clone, Debug)]
pub struct Loot {
    pub pos: V3,
    pub vel: V3,
    pub kind: u8,
    pub t: f32,
    pub life: f32,
    pub spin: f32,
}

#[derive(Clone, Debug)]
pub struct Floater {
    pub pos: V3,
    pub text: String,
    pub color: [f32; 4],
    pub life: f32,
    pub max_life: f32,
    pub big: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Interact {
    Elder,
    Rest(String),
    Teleport(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TouchRole {
    Joy,
    Look,
    Button(Btn),
    Held,
}

#[derive(Clone, Debug)]
struct Touch {
    id: i64,
    role: TouchRole,
    lx: f32,
    ly: f32,
}

#[derive(Clone, Debug, Default)]
pub struct SaveData {
    pub seed: u32,
    pub world_size: usize,
    pub isles: usize,
    pub lvl: i32,
    pub xp: i32,
    pub gold: i32,
    pub pots: i32,
    pub kills: i32,
    pub deaths: i32,
    pub hp: f32,
    pub mp: f32,
    pub el: usize,
    pub skill: usize,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub tod: f32,
    pub quest: u8,
    pub qkills: u32,
    /// Graphics preset (0 LOW, 1 MED, 2 HIGH). Stored as the extra `gfx` key.
    pub quality: usize,
    /// Pre-render time in seconds (HTML `world.pre`).
    pub pre_secs: i32,
    /// HTML `elixir` count (stored for save compatibility).
    pub elixir: i32,
    /// HTML `cyc` / `auto`: automatic save toggle (stored for save compatibility).
    pub auto: bool,
    /// HTML `view`: camera view mode 0..=3 (stored for save compatibility).
    pub view: usize,
    /// HTML `snd`: sound on/off (stored for save compatibility; no audio yet).
    pub sound_on: bool,
    /// HTML `safe`: respawn point X (NAN means use the world spawn).
    pub safe_x: f32,
    /// HTML `safe`: respawn point Z (NAN means use the world spawn).
    pub safe_z: f32,
    /// HTML `def`: terrain deformations (craters and mounds).
    pub def: Vec<world::Deform>,
    /// HTML `skx`: skill cooldowns.
    pub sk_cd: [f32; SKILL_SLOTS],
    /// Deep graphics tuning values, see `GFX_ROWS`. Stored as the extra `tune` key.
    pub tune: [f32; GFX_ROWS],
}

/// Title-screen pre-render wait before the world starts.
#[derive(Clone, Copy, Debug)]
pub struct Prerender {
    /// True when the wait ends with Continue, false for Create.
    pub cont: bool,
    pub left: f32,
    pub total: f32,
}

#[derive(Clone, Copy)]
struct Rng64(u64);
impl Rng64 {
    fn new(seed: u64) -> Self {
        Rng64(seed | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16777216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

pub struct Game {
    pub screen: Screen,
    pub w: f32,
    pub h: f32,
    pub time: f32,
    pub title_angle: f32,
    pub seed_input: u32,
    pub world_size: usize,
    pub isles: usize,
    pub quality: usize,
    /// Deep graphics settings panel is open.
    pub gfx_open: bool,
    pub render_dist: f32,
    pub lod_dist: f32,
    pub detail_dist: f32,
    pub grass_dist: f32,
    pub grass_density: f32,
    pub fog_scale: f32,
    pub mobs_limit: f32,
    pub particle_pct: f32,
    /// Bumped whenever a chunk-affecting graphics setting changes.
    pub gfx_ver: u32,
    pub pre_secs: i32,
    pub prerender: Option<Prerender>,
    pub cam_view: usize,
    pub auto_save_enabled: bool,
    pub sound_on: bool,
    pub safe_x: f32,
    pub safe_z: f32,
    pub world_generation: u64,
    pub has_save: bool,
    save_path: Option<std::path::PathBuf>,
    pending_save: Option<SaveData>,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub mobs: Vec<Mob>,
    pub colossi: Vec<Colossus>,
    mob_spawn_t: f32,
    pub projectiles: Vec<Projectile>,
    pub loot: Vec<Loot>,
    pub particles: Vec<Particle>,
    pub rings: Vec<RingFx>,
    /// Additive ribbons: sword swing, dodge dash, two fast-flight wing trails.
    pub trails: Vec<TrailFx>,
    ambient_fx_t: f32,
    pub floaters: Vec<Floater>,
    touches: Vec<Touch>,
    pub joy: V2,
    pub attack_hold: bool,
    /// Active hold-to-charge skill: (element, skill index, held time).
    pub charge: Option<(usize, usize, f32)>,
    /// Delayed skill explosions (meteors, supers, skyfall).
    pub booms: Vec<Boom>,
    /// Skill visuals that live in the world (auras, Doom holes).
    pub magic_fx: Vec<MagicFx>,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub cam_pos: V3,
    pub cam_target: V3,
    pub view: Mat4,
    pub proj: Mat4,
    pub view_proj: Mat4,
    pub shake: f32,
    /// Impact-frame / hitstop: freezes gameplay time briefly on heavy hits.
    pub hitstop: f32,
    pub hit_dur: f32,
    /// Camera punch offset (decays) applied on impact.
    pub cam_punch: f32,
    /// FOV kick (decays) applied on impact.
    pub fov_kick: f32,
    pub time_of_day: f32,
    pub sky: SkyPalette,
    pub banner_title: String,
    pub banner_sub: String,
    pub banner_t: f32,
    pub banner_dur: f32,
    pub toasts: Vec<(String, f32)>,
    pub flash_col: [f32; 4],
    pub flash_t: f32,
    pub flash_dur: f32,
    pub dialogue_open: bool,
    pub interact: Option<Interact>,
    pub region_name: Option<String>,
    last_region: Option<String>,
    last_dungeon: Option<String>,
    dungeon_active: bool,
    dungeon_center: V2,
    dungeon_boss: Option<usize>,
    pub quest: u8,
    pub quest_kills: u32,
    pub dawn_site: Site,
    pub elder: V2,
    pub spawn: V3,
    pub spawn_yaw: f32,
    auto_save_t: f32,
    mini_timer: f32,
    pub mini_cols: Vec<[f32; 4]>,
    pub mini_span: f32,
    rng: Rng64,
    pub os_paused: bool,
    pub quit_requested: bool,
    /// Measured frames per second, refreshed every 3 seconds.
    pub fps: u32,
    fps_frames: u32,
    fps_clock: std::time::Instant,
}

impl Game {
    pub fn new(save_path: Option<std::path::PathBuf>) -> Self {
        let epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x123456789);
        let mut g = Self {
            screen: Screen::Title,
            w: 800.0,
            h: 400.0,
            time: 0.0,
            title_angle: 0.6,
            seed_input: 0,
            world_size: 3,
            isles: 1,
            quality: DEFAULT_QUALITY,
            gfx_open: false,
            render_dist: RENDER_DIST_PRESET[DEFAULT_QUALITY],
            lod_dist: LOD_DIST_PRESET[DEFAULT_QUALITY],
            detail_dist: DETAIL_DIST_PRESET[DEFAULT_QUALITY],
            grass_dist: GRASS_DIST_PRESET[DEFAULT_QUALITY],
            grass_density: GRASS_DENSITY_PRESET[DEFAULT_QUALITY],
            fog_scale: QUALITY_FOG_MUL[DEFAULT_QUALITY],
            mobs_limit: QUALITY_MOBS[DEFAULT_QUALITY] as f32,
            particle_pct: PARTICLE_PCT_MAX,
            gfx_ver: 0,
            pre_secs: DEFAULT_PRE_SECS,
            prerender: None,
            cam_view: 0,
            auto_save_enabled: true,
            sound_on: true,
            safe_x: f32::NAN,
            safe_z: f32::NAN,
            world_generation: 0,
            has_save: false,
            save_path,
            pending_save: None,
            player: Player::default(),
            enemies: Vec::new(),
            mobs: Vec::new(),
            colossi: Vec::new(),
            mob_spawn_t: 0.0,
            projectiles: Vec::new(),
            loot: Vec::new(),
            particles: Vec::new(),
            rings: Vec::new(),
            trails: vec![
                TrailFx::new([1.0, 0.90, 0.62, 0.90], 0.66, 26),
                TrailFx::new([0.62, 0.85, 1.0, 0.85], 0.58, 24),
                TrailFx::new([0.62, 0.85, 1.0, 0.72], 0.55, 26),
                TrailFx::new([1.0, 0.88, 0.62, 0.72], 0.55, 26),
                TrailFx::new([1.0, 0.74, 0.28, 0.95], 1.25, 22),
            ],
            ambient_fx_t: 0.0,
            floaters: Vec::new(),
            touches: Vec::new(),
            joy: V2::default(),
            attack_hold: false,
            charge: None,
            booms: Vec::new(),
            magic_fx: Vec::new(),
            cam_yaw: 0.0,
            cam_pitch: 0.27,
            cam_pos: V3::new(30.0, 50.0, 40.0),
            cam_target: V3::new(30.0, 20.0, 10.0),
            view: Mat4::identity(),
            proj: Mat4::identity(),
            view_proj: Mat4::identity(),
            shake: 0.0,
            hitstop: 0.0,
            hit_dur: 0.0,
            cam_punch: 0.0,
            fov_kick: 0.0,
            time_of_day: 0.47,
            sky: world::sky_palette(0.47),
            banner_title: String::new(),
            banner_sub: String::new(),
            banner_t: 0.0,
            banner_dur: 2.8,
            toasts: Vec::new(),
            flash_col: [1.0, 1.0, 1.0, 0.0],
            flash_t: 0.0,
            flash_dur: 0.0,
            dialogue_open: false,
            interact: None,
            region_name: None,
            last_region: None,
            last_dungeon: None,
            dungeon_active: false,
            dungeon_center: V2::default(),
            dungeon_boss: None,
            quest: 0,
            quest_kills: 0,
            dawn_site: world::site_by_name("Dawnrest").expect("Dawnrest exists"),
            elder: V2::new(36.0, 12.0),
            spawn: V3::new(29.0, 15.0, 26.0),
            spawn_yaw: 0.0,
            auto_save_t: 0.0,
            mini_timer: 0.0,
            mini_cols: vec![[0.0, 0.0, 0.0, 1.0]; 121],
            mini_span: 96.0,
            rng: Rng64::new(epoch),
            os_paused: false,
            quit_requested: false,
            fps: 0,
            fps_frames: 0,
            fps_clock: std::time::Instant::now(),
        };
        // Prepare the title backdrop with the classic world.
        g.install_world(0);
        g.load_pending();
        g
    }

    fn load_pending(&mut self) {
        if let Some(path) = &self.save_path {
            if let Some(data) = load_from_file(path) {
                self.pending_save = Some(data);
                self.has_save = true;
            }
        }
    }

    /// Set the active world from a UI seed (0 = classic) and refresh Dawnrest.
    fn install_world(&mut self, seed_input: u32) {
        self.seed_input = seed_input;
        world::set_isles(ISLES_DENSITY[self.isles.min(2)]);
        world::set_grass_density(self.grass_density);
        world::set_world(world::seed_number(seed_input), WORLD_SIZES[self.world_size.min(3)]);
        self.world_generation = self.world_generation.wrapping_add(1);
        let site = world::site_by_name("Dawnrest").unwrap_or_else(|| self.dawn_site.clone());
        let (ex, ez) = world::rot_local(&site, 6.0, 2.5);
        self.elder = V2::new(ex, ez);
        let sx = site.pad_x + 4.2;
        let sz = site.pad_z + 2.0;
        self.spawn = V3::new(sx, world::floor_at(sx, sz) + 0.05, sz);
        self.spawn_yaw = (site.x - sx).atan2(site.z - sz);
        self.dawn_site = site;
        self.enemies.clear();
        self.mobs.clear();
        self.colossi.clear();
        self.mob_spawn_t = 0.0;
        self.projectiles.clear();
        self.loot.clear();
        self.particles.clear();
        self.rings.clear();
        for t in self.trails.iter_mut() {
            t.pts.clear();
        }
        self.floaters.clear();
        self.touches.clear();
        self.interact = None;
        self.dialogue_open = false;
        self.region_name = None;
        self.last_region = None;
        self.last_dungeon = None;
        self.dungeon_active = false;
        self.dungeon_boss = None;
        self.joy = V2::default();
        self.attack_hold = false;
        self.charge = None;
        self.player.attack = None;
        self.booms.clear();
        self.magic_fx.clear();
        self.mini_timer = 0.0;
    }

    pub fn resize(&mut self, w: f32, h: f32) {
        if w > 1.0 && h > 1.0 {
            self.w = w;
            self.h = h;
        }
    }

    pub fn set_title_seed(&mut self, seed: u32) {
        self.install_world(seed);
        self.player = Player::default();
    }

    pub fn start_new_world(&mut self) {
        let seed = self.seed_input;
        self.install_world(seed);
        self.player = Player::default();
        self.player.pos = self.spawn;
        self.player.yaw = self.spawn_yaw;
        self.player.hp = hp_max(1);
        self.player.mp = mp_max(1);
        self.quest = 0;
        self.quest_kills = 0;
        self.cam_yaw = self.spawn_yaw;
        self.cam_pitch = 0.27;
        self.time_of_day = 0.42;
        self.safe_x = self.spawn.x;
        self.safe_z = self.spawn.z;
        world::set_deforms(Vec::new());
        self.screen = Screen::Playing;
        self.banner("DAWNREST", "VILLAGE OF THE FIRST WAYPOINT");
        self.toast("FIND ELDER MAREN NEAR THE WAYSTONE");
        self.auto_save_t = 0.0;
        self.save_now(false);
    }

    pub fn continue_game(&mut self) {
        let Some(s) = self.pending_save.clone() else { return };
        self.world_size = s.world_size.min(3);
        self.isles = s.isles.min(2);
        self.quality = s.quality.min(2);
        let tune = if s.tune.iter().any(|v| *v > 0.0) { s.tune } else { preset_tune(s.quality) };
        self.set_tune(tune);
        self.pre_secs = s.pre_secs.clamp(PRE_MIN, PRE_MAX);
        self.prerender = None;
        self.cam_view = s.view.min(3);
        self.auto_save_enabled = s.auto;
        self.sound_on = s.sound_on;
        if s.safe_x.is_finite() && s.safe_z.is_finite() {
            self.safe_x = s.safe_x;
            self.safe_z = s.safe_z;
        } else {
            self.safe_x = self.spawn.x;
            self.safe_z = self.spawn.z;
        }
        world::set_deforms(s.def.clone());
        self.install_world(s.seed);
        self.player = Player::default();
        self.player.lvl = s.lvl.clamp(1, MAXLV);
        self.player.xp = s.xp.max(0);
        self.player.gold = s.gold.max(0);
        self.player.pots = s.pots.max(0);
        self.player.kills = s.kills.max(0);
        self.player.deaths = s.deaths.max(0);
        self.player.el = s.el.min(ELEMENTS.len() - 1);
        self.player.elixir = s.elixir.max(0);
        for i in 0..SKILL_SLOTS { self.player.sk_cd[i] = s.sk_cd[i].max(0.0); }
        let n_sk = ELEMENTS[self.player.el].skills.len();
        self.player.skill = s.skill.min(n_sk.saturating_sub(1));
        self.player.hp = if s.hp.is_finite() { s.hp.clamp(1.0, hp_max(self.player.lvl)) } else { hp_max(self.player.lvl) };
        self.player.mp = if s.mp.is_finite() { s.mp.clamp(0.0, mp_max(self.player.lvl)) } else { mp_max(self.player.lvl) };
        let x = if s.x.is_finite() { s.x } else { self.spawn.x };
        let z = if s.z.is_finite() { s.z } else { self.spawn.z };
        self.player.pos = V3::new(x, world::floor_at(x, z) + 0.05, z);
        self.player.yaw = if s.yaw.is_finite() { s.yaw } else { self.spawn_yaw };
        self.cam_yaw = if s.cam_yaw.is_finite() { s.cam_yaw } else { self.player.yaw };
        self.cam_pitch = if s.cam_pitch.is_finite() { s.cam_pitch.clamp(-0.45, 1.2) } else { 0.27 };
        self.time_of_day = if s.tod.is_finite() { s.tod.rem_euclid(1.0) } else { 0.42 };
        self.quest = s.quest.min(3);
        self.quest_kills = s.qkills;
        self.screen = Screen::Playing;
        self.auto_save_t = 0.0;
        self.toast("WELCOME BACK, WANDERER");
    }

    // -----------------------------------------------------------------------
    // Saving
    // -----------------------------------------------------------------------

    /// Save file in the HTML v2 JSON format. Key names follow the HTML game:
    /// `cam` is cam_yaw, `q` is the quest stage, `world` holds the title setup.
    pub fn save_string(&self) -> String {
        let p = &self.player;
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let size = WORLD_SIZE_KEYS[self.world_size.min(3)];
        let isles = ISLES_KEYS[self.isles.min(2)];
        let gfx = QUALITY_KEYS[self.quality.min(2)];
        let pre = self.pre_secs.clamp(PRE_MIN, PRE_MAX);
        let safe_json = if self.safe_x.is_finite() && self.safe_z.is_finite() {
            format!("{{\"x\":{:.2},\"z\":{:.2}}}", self.safe_x, self.safe_z)
        } else {
            "null".to_string()
        };
        let defs = world::get_deforms();
        let mut def_json = String::from("[");
        for (i, d) in defs.iter().enumerate() {
            if i > 0 {
                def_json.push(',');
            }
            // HTML `def` entry shape: {x, z, r, h, t, s}.
            def_json.push_str(&format!("{{{{\"x\":{:.2},\"z\":{:.2},\"r\":{:.2},\"h\":{:.2},\"t\":\"{}\",\"s\":{}}}}}", d.x, d.z, d.r, d.h, d.t, d.s));
        }
        def_json.push(']');
        let mut skx_json = String::from("{");
        let mut first = true;
        for (i, c) in self.player.sk_cd.iter().enumerate() {
            if *c > 0.0 {
                if !first { skx_json.push(','); }
                first = false;
                skx_json.push_str(&format!("\"{}\":{:.3}", i, c));
            }
        }
        skx_json.push('}');
        let cyc = if self.auto_save_enabled { "true" } else { "false" };
        let snd = if self.sound_on { "true" } else { "false" };
        let auto = if self.auto_save_enabled { "true" } else { "false" };
        format!(
            "{{\"v\":2,\"lvl\":{},\"xp\":{},\"gold\":{},\"pots\":{},\"kills\":{},\"deaths\":{},\"hp\":{:.2},\"mp\":{:.2},\"elixir\":{},\"cyc\":{},\"skx\":{},\"skill\":{},\"el\":{},\"x\":{:.2},\"y\":{:.2},\"z\":{:.2},\"fly\":{},\"yaw\":{:.3},\"cam\":{:.3},\"pitch\":{:.3},\"view\":{},\"tod\":{:.4},\"auto\":{},\"q\":{},\"qkills\":{},\"snd\":{},\"safe\":{},\"world\":{{\"seed\":\"{}\",\"seedNum\":{},\"size\":\"{}\",\"isles\":\"{}\",\"pre\":{}}},\"def\":{},\"gfx\":\"{}\",\"tune\":[{:.0},{:.0},{:.0},{:.0},{:.2},{:.2},{:.0},{:.0}],\"t\":{}}}",
            p.lvl, p.xp, p.gold, p.pots, p.kills, p.deaths, p.hp, p.mp, p.elixir, cyc, skx_json, p.skill, p.el,
            p.pos.x, p.pos.y, p.pos.z, if p.fly { "true" } else { "false" },
            p.yaw, self.cam_yaw, self.cam_pitch, self.cam_view, self.time_of_day, auto, self.quest, self.quest_kills,
            snd, safe_json, self.seed_input, self.seed_input, size, isles, pre, def_json, gfx,
            self.render_dist, self.lod_dist, self.detail_dist, self.grass_dist, self.grass_density, self.fog_scale,
            self.mobs_limit, self.particle_pct, t
        )
    }

    pub fn save_now(&mut self, announce: bool) {
        if self.screen == Screen::Title {
            return;
        }
        let s = self.save_string();
        let mut ok = false;
        if let Some(path) = &self.save_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            ok = std::fs::write(path, s.as_bytes()).is_ok();
            if ok {
                self.has_save = true;
                self.pending_save = parse_save(&s);
            }
        }
        if announce {
            if ok || self.save_path.is_none() {
                self.toast("GAME SAVED");
            } else {
                self.toast("SAVE FAILED");
            }
        }
    }

    pub fn delete_save(&mut self) {
        if let Some(path) = &self.save_path {
            let _ = std::fs::remove_file(path);
        }
        self.has_save = false;
        self.pending_save = None;
    }

    // -----------------------------------------------------------------------
    // Feedback
    // -----------------------------------------------------------------------

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toasts.push((msg.into(), 3.2));
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn banner(&mut self, title: impl Into<String>, sub: impl Into<String>) {
        self.banner_title = title.into();
        self.banner_sub = sub.into();
        self.banner_t = 2.8;
        self.banner_dur = 2.8;
    }

    fn flash(&mut self, color: [f32; 3], alpha: f32, dur: f32) {
        self.flash_col = [color[0], color[1], color[2], alpha];
        self.flash_t = dur;
        self.flash_dur = dur;
    }

    fn floater(&mut self, pos: V3, text: impl Into<String>, color: [f32; 4], big: bool) {
        self.floaters.push(Floater { pos, text: text.into(), color, life: 1.05, max_life: 1.05, big });
        if self.floaters.len() > 40 {
            self.floaters.remove(0);
        }
    }

    fn burst(&mut self, pos: V3, count: usize, color: [f32; 4], speed: f32, life: f32, size: f32, gravity: f32, up: f32) {
        for _ in 0..count {
            if self.particles.len() >= self.particle_cap() {
                break;
            }
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let h = self.rng.range(0.1, 1.0) * speed;
            let v = V3::new(a.cos() * h, self.rng.range(0.2, 1.0) * speed * 0.75 + up, a.sin() * h);
            let l = life * self.rng.range(0.65, 1.25);
            let c = [color[0], color[1], color[2], color[3] * self.rng.range(0.75, 1.0)];
            self.particles.push(Particle {
                pos: pos + V3::new(self.rng.range(-0.25, 0.25), self.rng.range(-0.1, 0.3), self.rng.range(-0.25, 0.25)),
                vel: v,
                life: l,
                max_life: l,
                size: size * self.rng.range(0.65, 1.3),
                color: c,
                gravity,
                drag: 1.3,
            });
        }
    }

    fn ring(&mut self, pos: V3, radius: f32, max_radius: f32, life: f32, color: [f32; 4]) {
        self.rings.push(RingFx { pos, radius, max_radius, life, max_life: life, color });
        if self.rings.len() > 18 {
            self.rings.remove(0);
        }
    }

    /// Impact frame: flash, lines, particles, ring, camera punch, fov kick and
    /// a brief hitstop. Matches the HTML `impactFrame(pos, heavy, col)`.
    pub fn impact_frame(&mut self, pos: V3, heavy: f32, col: [f32; 4]) {
        let ri = rank_idx(self.player.lvl) as f32;
        let impact_dur = 0.07 + 0.014 * ri + 0.0022 * self.player.lvl as f32;
        let dur = impact_dur * if heavy > 1.4 { 1.6 } else if heavy > 1.0 { 1.25 } else { 1.0 };
        let dur = dur.min(0.2);
        let inten = (1.0 + 0.16 * ri + 0.012 * self.player.lvl as f32) * heavy;
        self.hitstop = self.hitstop.max(dur);
        self.hit_dur = dur;
        self.shake = self.shake.max(0.12 * inten);
        self.cam_punch = self.cam_punch.max(0.35 * inten.min(3.0));
        self.fov_kick = self.fov_kick.max(-3.0 - inten * 1.5);
        // Flash overlay.
        self.flash_col = [col[0], col[1], col[2], (0.35 + inten * 0.16).clamp(0.0, 0.95)];
        self.flash_t = self.flash_t.max(dur * 2.4 + 0.08);
        self.flash_dur = self.flash_t;
        // Ring + burst particles.
        self.ring(pos, 0.3, 1.0 + inten * 0.4, dur * 3.0 + 0.12, [col[0], col[1], col[2], 0.7]);
        self.ring(pos, 0.12, 0.45 + inten * 0.2, dur * 2.0 + 0.08, [1.0, 0.98, 0.86, 0.6]);
        self.burst(pos, (8.0 + inten * 4.0) as usize, col, 6.0, 0.3, 0.22, 8.0, 1.5);
        self.burst(pos, (6.0 + inten * 3.0) as usize, [1.0, 0.98, 0.86, 0.85], 7.5, 0.35, 0.26, 9.0, 1.8);
    }

    // -----------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------

    fn role_button(&self, btn: Btn) -> bool {
        self.touches.iter().any(|t| t.role == TouchRole::Button(btn))
    }

    pub fn is_button_held(&self, btn: Btn) -> bool {
        self.role_button(btn)
    }

    /// Selected skill on the player's current element.
    pub fn selected_skill(&self) -> Skill {
        let e = ELEMENTS[self.player.el];
        let si = self.player.skill.min(e.skills.len().saturating_sub(1));
        e.skills[si]
    }

    pub fn selected_slot(&self) -> usize {
        let e = ELEMENTS[self.player.el];
        let si = self.player.skill.min(e.skills.len().saturating_sub(1));
        SKILL_OFF[self.player.el] + si
    }

    pub fn pointer_down(&mut self, id: i64, x: f32, y: f32) {
        if self.touches.iter().any(|t| t.id == id) {
            return;
        }
        let (w, h) = (self.w, self.h);
        // The deep graphics panel sits above every screen and takes all input while open.
        if self.gfx_open {
            for hit in ui::gfx_buttons(w, h) {
                if hit.contains(x, y) {
                    self.gfx_action(hit.btn);
                    return;
                }
            }
            return;
        }
        match self.screen {
            Screen::Title => {
                // The pre-render wait blocks title buttons.
                if self.prerender.is_some() {
                    return;
                }
                let hits = ui::title_buttons(w, h, self.has_save);
                for hit in hits {
                    if hit.contains(x, y) {
                        self.title_action(hit.btn);
                        return;
                    }
                }
            }
            Screen::Paused => {
                let hits = ui::pause_buttons(w, h);
                for hit in hits {
                    if hit.contains(x, y) {
                        self.pause_action(hit.btn);
                        return;
                    }
                }
            }
            Screen::Playing => {
                if self.dialogue_open {
                    let r = ui::dialogue_rects(w, h);
                    if r.a.contains(x, y) {
                        self.dialogue_action(0);
                    } else if r.b.contains(x, y) {
                        self.dialogue_action(1);
                    } else if r.close.contains(x, y) {
                        self.dialogue_open = false;
                    }
                    return;
                }
                if self.player.dead_t > 0.0 {
                    return;
                }
                // Potion chip in the stats panel.
                let pot = ui::potion_hit(w, h);
                if pot.contains(x, y) {
                    self.use_potion();
                    return;
                }
                let vh = ui::view_hit(w, h);
                if vh.contains(x, y) {
                    self.cam_view = (self.cam_view + 1) % 4;
                    self.toast(format!("VIEW {}", self.cam_view));
                    return;
                }
                // On-screen buttons (one gem per skill of the current element).
                let n_sk = ELEMENTS[self.player.el].skills.len();
                let buttons = ui::game_buttons(w, h, n_sk);
                for hit in buttons {
                    if hit.contains(x, y) {
                        match hit.btn {
                            Btn::Pause => {
                                self.open_pause();
                                return;
                            }
                            Btn::Attack => {
                                self.attack_hold = true;
                                self.try_start_attack();
                                self.touches.push(Touch { id, role: TouchRole::Button(Btn::Attack), lx: x, ly: y });
                            }
                            Btn::Jump => {
                                self.do_jump();
                                self.touches.push(Touch { id, role: TouchRole::Button(Btn::Jump), lx: x, ly: y });
                            }
                            Btn::Dodge => {
                                self.do_dodge();
                                self.touches.push(Touch { id, role: TouchRole::Button(Btn::Dodge), lx: x, ly: y });
                            }
                            Btn::SkillAt(i) => {
                                let n = ELEMENTS[self.player.el].skills.len();
                                let i = (i as usize).min(n.saturating_sub(1));
                                if self.charge.is_none() {
                                    self.player.skill = i;
                                }
                                self.press_skill();
                                let role = if self.charge.is_some() {
                                    TouchRole::Button(Btn::SkillAt(i as u8))
                                } else {
                                    TouchRole::Held
                                };
                                self.touches.push(Touch { id, role, lx: x, ly: y });
                            }
                            Btn::Fly => {
                                self.player.fly = !self.player.fly;
                                if self.player.fly {
                                    self.player.vel.y = 2.5;
                                    self.player.on_ground = false;
                                    self.toast("FLIGHT ON - LOOK UP OR DOWN TO CLIMB OR DIVE");
                                } else {
                                    self.toast("FLIGHT OFF");
                                }
                                self.touches.push(Touch { id, role: TouchRole::Held, lx: x, ly: y });
                            }
                            Btn::Sprint => {
                                self.player.sprint = !self.player.sprint;
                                self.toast(if self.player.sprint { "SPRINT ON" } else { "SPRINT OFF" });
                                self.touches.push(Touch { id, role: TouchRole::Held, lx: x, ly: y });
                            }
                            Btn::Time => {
                                let t = self.time_of_day.rem_euclid(1.0);
                                self.time_of_day = if t < 0.2 { 0.27 } else if t < 0.4 { 0.5 } else if t < 0.62 { 0.72 } else if t < 0.85 { 0.0 } else { 0.27 };
                                let label = time_label(self.time_of_day);
                                self.toast(format!("TIME: {label}"));
                                self.touches.push(Touch { id, role: TouchRole::Held, lx: x, ly: y });
                            }
                            Btn::Sound => {
                                self.sound_on = !self.sound_on;
                                self.toast(if self.sound_on { "SOUND ON" } else { "SOUND OFF" });
                                self.touches.push(Touch { id, role: TouchRole::Held, lx: x, ly: y });
                            }
                            Btn::ElemAt(i) => {
                                self.charge = None;
                                self.player.attack = None;
                                let i = (i as usize) % ELEMENTS.len();
                                if self.player.el != i {
                                    self.player.el = i;
                                    self.player.skill = 0;
                                    let e = ELEMENTS[i];
                                    let s = e.skills[0];
                                    self.toast(format!("{} - {} ({} MP)", e.name, s.name, s.mp as i32));
                                }
                                self.touches.push(Touch { id, role: TouchRole::Held, lx: x, ly: y });
                            }
                            Btn::GfxOpen => {
                                self.gfx_open = true;
                                self.cancel_pointers();
                                return;
                            }
                            _ => {}
                        }
                        return;
                    }
                }
                // Interaction prompt.
                if self.interact.is_some() {
                    let hit = ui::interact_hit(w, h);
                    if hit.contains(x, y) {
                        self.do_interact();
                        self.touches.push(Touch { id, role: TouchRole::Held, lx: x, ly: y });
                        return;
                    }
                }
                let s = ui::ui_scale(w, h);
                let (jx, jy) = ui::joy_center(w, h, s);
                let jr = ui::joy_radius(s);
                let d = ((x - jx).powi(2) + (y - jy).powi(2)).sqrt();
                let in_joy_zone = x < jr * 3.1 && y > h - jr * 3.1;
                if d < jr * 1.75 || in_joy_zone {
                    self.touches.push(Touch { id, role: TouchRole::Joy, lx: 0.0, ly: 0.0 });
                    self.update_joy();
                    return;
                }
                if x > w * 0.22 {
                    self.touches.push(Touch { id, role: TouchRole::Look, lx: x, ly: y });
                }
            }
        }
    }

    fn update_joy(&mut self) {
        let s = ui::ui_scale(self.w, self.h);
        let (jx, jy) = ui::joy_center(self.w, self.h, s);
        let jr = ui::joy_radius(s);
        let joyful = self.touches.iter().find(|t| t.role == TouchRole::Joy).cloned();
        if let Some(t) = joyful {
            let dx = (t.lx - jx) / jr;
            let dy = -(t.ly - jy) / jr;
            let l = (dx * dx + dy * dy).sqrt();
            self.joy = if l > 1.0 { V2::new(dx / l, dy / l) } else { V2::new(dx, dy) };
        } else {
            self.joy = V2::default();
        }
    }

    pub fn pointer_move(&mut self, id: i64, x: f32, y: f32) {
        let mut look_delta: Option<(f32, f32)> = None;
        for t in self.touches.iter_mut() {
            if t.id != id {
                continue;
            }
            match t.role {
                TouchRole::Joy => {
                    t.lx = x;
                    t.ly = y;
                }
                TouchRole::Look => {
                    look_delta = Some((x - t.lx, y - t.ly));
                    t.lx = x;
                    t.ly = y;
                }
                _ => {}
            }
        }
        if self.screen == Screen::Playing && !self.dialogue_open && self.player.dead_t <= 0.0 {
            if let Some((dx, dy)) = look_delta {
                self.cam_yaw -= dx * 0.0048;
                self.cam_pitch = clamp(self.cam_pitch + dy * 0.0038, -0.48, 1.18);
            }
        }
        if self.touches.iter().any(|t| t.role == TouchRole::Joy && t.id == id) {
            self.update_joy();
        }
    }

    pub fn pointer_up(&mut self, id: i64) {
        let was_attack = self.touches.iter().any(|t| t.id == id && t.role == TouchRole::Button(Btn::Attack));
        let was_skill = self.touches.iter().any(|t| t.id == id && matches!(t.role, TouchRole::Button(Btn::SkillAt(_))));
        self.touches.retain(|t| t.id != id);
        if was_attack {
            self.attack_hold = self.touches.iter().any(|t| t.role == TouchRole::Button(Btn::Attack));
        }
        if was_skill && self.charge.is_some() {
            self.release_charge();
        }
        self.update_joy();
    }

    pub     fn cancel_pointers(&mut self) {
        self.touches.clear();
        self.joy = V2::default();
        self.attack_hold = false;
        self.charge = None;
        self.player.attack = None;
    }

    /// Returns true when the app should close (back pressed on the title screen).
    pub fn on_back(&mut self) -> bool {
        match self.screen {
            Screen::Title => true,
            Screen::Playing => {
                if self.dialogue_open {
                    self.dialogue_open = false;
                } else {
                    self.open_pause();
                }
                false
            }
            Screen::Paused => {
                self.resume();
                false
            }
        }
    }

    /// Called by the Android glue when the app loses focus or is paused.
    pub fn on_os_pause(&mut self) {
        self.cancel_pointers();
        if self.screen == Screen::Playing {
            self.open_pause();
        }
    }

    pub fn open_pause(&mut self) {
        self.cancel_pointers();
        self.screen = Screen::Paused;
        self.save_now(false);
    }

    pub fn resume(&mut self) {
        self.cancel_pointers();
        self.screen = Screen::Playing;
    }

    pub fn fog_mul(&self) -> f32 {
        self.fog_scale
    }
    /// Chunk radius for the current draw distance. Presets give 3 / 4 / 5.
    pub fn chunk_radius(&self) -> i32 {
        (self.render_dist / world::CHUNK).round().clamp(2.0, 6.0) as i32
    }
    /// Chunks to keep loaded (one ring more than the drawn radius, capped at 6).
    pub fn load_radius(&self) -> i32 {
        (self.chunk_radius() + 1).clamp(3, 6)
    }
    /// Fog (start, end) in metres. The end follows the draw distance and the fog scale.
    pub fn fog_range(&self) -> (f32, f32) {
        let end = (self.render_dist + 140.0) * self.fog_scale;
        (end * 0.326, end)
    }
    pub fn mob_cap(&self) -> usize {
        self.mobs_limit.round().clamp(10.0, 200.0) as usize
    }
    pub fn particle_cap(&self) -> usize {
        (QUALITY_PARTICLES[self.quality.min(2)] as f32 * self.particle_pct / 100.0).round().max(10.0) as usize
    }

    pub fn tune(&self) -> [f32; GFX_ROWS] {
        [
            self.render_dist,
            self.lod_dist,
            self.detail_dist,
            self.grass_dist,
            self.grass_density,
            self.fog_scale,
            self.mobs_limit,
            self.particle_pct,
        ]
    }

    pub fn set_tune(&mut self, t: [f32; GFX_ROWS]) {
        let t = clamp_tune(t);
        self.render_dist = t[0];
        self.lod_dist = t[1];
        self.detail_dist = t[2];
        self.grass_dist = t[3];
        self.grass_density = t[4];
        self.fog_scale = t[5];
        self.mobs_limit = t[6];
        self.particle_pct = t[7];
        self.gfx_ver = self.gfx_ver.wrapping_add(1);
        world::set_grass_density(self.grass_density);
    }

    pub fn gfx_row_value(&self, row: usize) -> String {
        match row {
            0 => format!("{} M", self.render_dist.round() as i32),
            1 => format!("{} M", self.lod_dist.round() as i32),
            2 => format!("{} M", self.detail_dist.round() as i32),
            3 => format!("{} M", self.grass_dist.round() as i32),
            4 => format!("{}%", (self.grass_density * 100.0).round() as i32),
            5 => format!("{}%", (self.fog_scale * 100.0).round() as i32),
            6 => format!("{}", self.mobs_limit.round() as i32),
            _ => format!("{}%", self.particle_pct.round() as i32),
        }
    }

    pub fn adjust_gfx(&mut self, row: usize, dir: i32) {
        let mut t = self.tune();
        let (lo, hi, step) = match row {
            0 => (RENDER_DIST_MIN, RENDER_DIST_MAX, RENDER_DIST_STEP),
            1 => (LOD_DIST_MIN, LOD_DIST_MAX, LOD_DIST_STEP),
            2 => (DETAIL_DIST_MIN, DETAIL_DIST_MAX, DETAIL_DIST_STEP),
            3 => (GRASS_DIST_MIN, GRASS_DIST_MAX, GRASS_DIST_STEP),
            4 => (GRASS_DENSITY_MIN, GRASS_DENSITY_MAX, GRASS_DENSITY_STEP),
            5 => (FOG_MIN, FOG_MAX, FOG_STEP),
            6 => (MOBS_MIN, MOBS_MAX, MOBS_STEP),
            _ => (PARTICLE_PCT_MIN, PARTICLE_PCT_MAX, PARTICLE_PCT_STEP),
        };
        if row < GFX_ROWS {
            let v = (t[row] / step).round() * step + dir as f32 * step;
            t[row] = (v.round() / step).round() * step;
            t[row] = t[row].clamp(lo, hi);
            self.set_tune(t);
            self.toast(format!("{}: {}", GFX_LABELS[row], self.gfx_row_value(row)));
        }
    }

    /// Apply a graphics preset and reset the deep tuning rows to that preset.
    fn set_quality(&mut self, q: usize) {
        self.quality = q.min(2);
        self.set_tune(preset_tune(self.quality));
        if self.quality == 0 {
            self.fog_scale = QUALITY_FOG_MUL[0];
        }
        self.toast(format!("GRAPHICS: {}", QUALITY_NAMES[self.quality]));
    }

    fn gfx_action(&mut self, btn: Btn) {
        match btn {
            Btn::GfxOpen => {
                self.gfx_open = true;
                self.cancel_pointers();
            }
            Btn::GfxClose => self.gfx_open = false,
            Btn::GfxMinus(r) => self.adjust_gfx(r as usize, -1),
            Btn::GfxPlus(r) => self.adjust_gfx(r as usize, 1),
            Btn::GfxPreset(q) => {
                let q = (q as usize).min(2);
                self.quality = q;
                self.set_tune(preset_tune(q));
                self.fog_scale = QUALITY_FOG_MUL[q];
                self.toast(format!("GRAPHICS PRESET: {}", QUALITY_NAMES[q]));
            }
            _ => {}
        }
    }

    fn step_pre(&mut self, dir: i32) {
        let count = (PRE_MAX - PRE_MIN) / PRE_STEP + 1;
        let n = (self.pre_secs - PRE_MIN) / PRE_STEP;
        let n = (n + dir).rem_euclid(count);
        self.pre_secs = PRE_MIN + n * PRE_STEP;
        self.toast(format!("PRE-RENDER TIME: {} S", self.pre_secs));
    }

    /// Start the pre-render wait, then create or continue the world.
    fn begin_entry(&mut self, cont: bool) {
        if cont && self.pending_save.is_none() {
            return;
        }
        let total = self.pre_secs.clamp(PRE_MIN, PRE_MAX) as f32;
        self.prerender = Some(Prerender { cont, left: total, total });
    }

    fn title_action(&mut self, btn: Btn) {
        match btn {
            Btn::Continue => self.begin_entry(true),
            Btn::QualityLow => self.set_quality(0),
            Btn::QualityMed => self.set_quality(1),
            Btn::QualityHigh => self.set_quality(2),
            Btn::GfxOpen => {
                self.gfx_open = true;
                self.cancel_pointers();
            }
            Btn::PrePrev => self.step_pre(-1),
            Btn::PreNext => self.step_pre(1),
            Btn::SeedPrev => {
                let n = if self.seed_input == 0 { 9 } else { self.seed_input - 1 };
                self.set_title_seed(n);
            }
            Btn::SeedNext => {
                let n = (self.seed_input + 1) % 10;
                self.set_title_seed(n);
            }
            Btn::SeedRandom => {
                let mut n = 1 + (self.rng.next_u64() % 9) as u32;
                if n == self.seed_input {
                    n = 1 + n % 9;
                }
                self.set_title_seed(n);
            }
            Btn::WorldSize => {
                self.world_size = (self.world_size + 1) % WORLD_SIZES.len();
                let seed = self.seed_input;
                self.install_world(seed);
                self.player = Player::default();
            }
            Btn::Isles => {
                self.isles = (self.isles + 1) % ISLES_NAMES.len();
                let seed = self.seed_input;
                self.install_world(seed);
                self.player = Player::default();
            }
            Btn::Create => self.begin_entry(false),
            _ => {}
        }
    }

    fn pause_action(&mut self, btn: Btn) {
        match btn {
            Btn::Resume => self.resume(),
            Btn::Save => self.save_now(true),
            Btn::GfxOpen => {
                self.gfx_open = true;
                self.cancel_pointers();
            }
            Btn::Time => self.cycle_time(),
            Btn::Sound => {
                self.sound_on = !self.sound_on;
                self.toast(if self.sound_on { "SOUND ON" } else { "SOUND OFF" });
            }
            Btn::Quit => {
                self.save_now(false);
                self.load_pending();
                self.install_world(0);
                self.player = Player::default();
                self.time_of_day = 0.47;
                self.screen = Screen::Title;
                self.toast("SAVE KEPT - CONTINUE WHEN READY");
            }
            _ => {}
        }
    }

    fn cycle_time(&mut self) {
        let t = self.time_of_day.rem_euclid(1.0);
        self.time_of_day = if t < 0.2 { 0.27 } else if t < 0.4 { 0.5 } else if t < 0.62 { 0.72 } else if t < 0.85 { 0.0 } else { 0.27 };
        let label = time_label(self.time_of_day);
        self.toast(format!("TIME OF DAY: {label}"));
    }

    // -----------------------------------------------------------------------
    // Player actions
    // -----------------------------------------------------------------------

    fn do_jump(&mut self) {
        let p = &mut self.player;
        if p.dead_t > 0.0 || self.dialogue_open {
            return;
        }
        if p.fly {
            p.vel.y = 8.5;
            if self.sound_on { crate::audio::play(crate::audio::Sound::Jump); }
        } else if p.on_ground {
            p.vel.y = 9.2;
            p.on_ground = false;
            if self.sound_on { crate::audio::play(crate::audio::Sound::Jump); }
        }
    }

    fn do_dodge(&mut self) {
        if self.dialogue_open || self.player.dead_t > 0.0 || self.player.dodge_cd > 0.0 {
            return;
        }
        let (j, cy) = (self.joy, self.cam_yaw);
        let f = V2::new(cy.sin(), cy.cos());
        // Screen-right in world space (right-handed, Y up).
        let r = V2::new(-cy.cos(), cy.sin());
        let mut d = f * j.y + r * j.x;
        let l = (d.x * d.x + d.y * d.y).sqrt();
        if l < 0.2 {
            d = V2::new(self.player.yaw.sin(), self.player.yaw.cos());
        } else {
            d = d * (1.0 / l);
        }
        self.player.dodge_dir = d;
        self.player.dodge_t = 0.32;
        self.player.dodge_cd = 0.85;
        self.player.invuln = self.player.invuln.max(0.42);
        self.player.attack = None;
        self.player.vel.x = d.x * 23.0;
        self.player.vel.z = d.y * 23.0;
        if self.player.fly {
            self.player.vel.y = -3.0;
        }
        self.player.yaw = d.x.atan2(d.y);
        self.burst(self.player.pos + V3::new(0.0, 0.8, 0.0), 10, [0.72, 0.90, 1.0, 0.6], 5.0, 0.35, 0.22, 1.0, 0.0);
    }

    fn try_start_attack(&mut self) {
        if self.dialogue_open || self.player.dead_t > 0.0 || self.player.dodge_t > 0.0 || self.player.attack.is_some() || self.charge.is_some() {
            return;
        }
        if self.player.combo_start > self.time + 0.08 {
            return;
        }
        if self.time > self.player.combo_reset_at {
            self.player.combo = 0;
        }
        let kind = self.player.combo as usize % ATTACKS.len();
        let (dur, hit_t, _, _, _, _) = ATTACKS[kind];
        // Soft auto-face: nearest enemy within 7m, else the direction we are moving, else camera.
        let mut face = self.cam_yaw;
        let pxz = V2::new(self.player.pos.x, self.player.pos.z);
        let mut best = 7.0f32;
        for e in &self.enemies {
            if !e.alive {
                continue;
            }
            let d = e.pos.dist_xz(self.player.pos);
            if d < best && (e.pos.y - self.player.pos.y).abs() < 7.0 {
                best = d;
                face = (e.pos.x - self.player.pos.x).atan2(e.pos.z - self.player.pos.z);
            }
        }
        for m in &self.mobs {
            if !m.alive {
                continue;
            }
            let d = m.pos.dist_xz(self.player.pos);
            if d < best && (m.pos.y - self.player.pos.y).abs() < 7.0 {
                best = d;
                face = (m.pos.x - self.player.pos.x).atan2(m.pos.z - self.player.pos.z);
            }
        }
        if best >= 7.0 {
            let (j, cy) = (self.joy, self.cam_yaw);
            let f = V2::new(cy.sin(), cy.cos());
            let r = V2::new(-cy.cos(), cy.sin());
            let d = f * j.y + r * j.x;
            if j.x * j.x + j.y * j.y > 0.06 {
                face = d.x.atan2(d.y);
            }
        }
        self.player.yaw = face;
        if self.player.on_ground && !self.player.fly {
            self.player.vel.x += face.sin() * 3.2;
            self.player.vel.z += face.cos() * 3.2;
        }
        self.player.attack = Some(Attack { kind: kind as u8, t: 0.0, dur, hit_t, hit_done: false });
        self.player.combo = ((kind + 1) % ATTACKS.len()) as u8;
        self.player.combo_reset_at = self.time + dur + 0.72;
        self.player.combo_start = self.time + dur + 0.05;
        let _ = pxz;
    }

    fn do_player_hit(&mut self) {
        let Some(atk) = self.player.attack.clone() else { return };
        let (_, _, dmg, rng, arc, knock) = ATTACKS[atk.kind as usize % ATTACKS.len()];
        let fx = self.player.yaw.sin();
        let fz = self.player.yaw.cos();
        let mut hits = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.alive {
                continue;
            }
            let dx = e.pos.x - self.player.pos.x;
            let dz = e.pos.z - self.player.pos.z;
            let dist = (dx * dx + dz * dz).sqrt() - e.radius;
            if dist > rng {
                continue;
            }
            if (e.pos.y - self.player.pos.y).abs() > 5.5 + e.height * 0.6 {
                continue;
            }
            let l = (dx * dx + dz * dz).sqrt().max(0.001);
            let dot = clamp((dx * fx + dz * fz) / l, -1.0, 1.0);
            if dot.acos() > arc + e.radius / l.max(1.0) * 0.35 {
                continue;
            }
            hits.push((i, dmg, V2::new(dx / l, dz / l), knock, dot));
        }
        let mut mob_hits = Vec::new();
        for (i, m) in self.mobs.iter().enumerate() {
            if !m.alive {
                continue;
            }
            let dx = m.pos.x - self.player.pos.x;
            let dz = m.pos.z - self.player.pos.z;
            let l = (dx * dx + dz * dz).sqrt().max(0.001);
            if l - m.rad > rng {
                continue;
            }
            if (m.pos.y - self.player.pos.y).abs() > 5.5 + m.sp().size * 1.1 {
                continue;
            }
            let dot = clamp((dx * fx + dz * fz) / l, -1.0, 1.0);
            if dot.acos() > arc + m.rad / l.max(1.0) * 0.35 {
                continue;
            }
            mob_hits.push((i, V2::new(dx / l, dz / l), dot));
        }
        if hits.is_empty() && mob_hits.is_empty() {
            let p = self.player.pos + V3::new(fx * 1.8, 1.4, fz * 1.8);
            self.burst(p, 3, [1.0, 1.0, 1.0, 0.35], 2.5, 0.22, 0.12, 0.5, 0.0);
            return;
        }
        let heavy = (dmg * 0.055).clamp(1.0, 2.2);
        for (i, base, dir, kn, _) in hits {
            let crit = self.rng.f() < 0.12 + rank_idx(self.player.lvl) as f32 * 0.02;
            let amount = base * dmg_mul(self.player.lvl) * if crit { 1.6 } else { 1.0 };
            self.hit_enemy(i, amount, dir, kn, heavy, [1.0, 0.88, 0.62, 1.0], crit);
        }
        for (i, dir, _) in mob_hits {
            let crit = self.rng.f() < 0.12 + rank_idx(self.player.lvl) as f32 * 0.02;
            let amount = dmg * dmg_mul(self.player.lvl) * if crit { 1.6 } else { 1.0 };
            self.hit_mob(i, amount, dir, knock);
        }
    }

    /// Damage a wild mob. Small mobs are launched further; big ones barely move.
    fn hit_mob(&mut self, idx: usize, dmg: f32, dir: V2, knock: f32) {
        if idx >= self.mobs.len() || !self.mobs[idx].alive {
            return;
        }
        let (pos, died) = {
            let m = &mut self.mobs[idx];
            let rolled = (dmg + 0.5).floor().max(1.0);
            m.hp -= rolled;
            m.hit_t = 0.24;
            m.stun = m.stun.max(0.18);
            let sp = m.sp();
            let mass = sp.size.max(0.5) * if sp.dom == mobs::AIR && sp.size > 3.0 { 8.0 } else { 1.0 };
            m.vel.x += dir.x * knock / mass;
            m.vel.z += dir.y * knock / mass;
            m.flee = 4.0;
            (m.pos + V3::new(0.0, m.sp().size * 0.9, 0.0), m.hp <= 0.0)
        };
        self.floater(pos, format!("{:.0}", dmg), [1.0, 0.96, 0.88, 1.0], false);
        self.impact_frame(pos, 1.0, [1.0, 0.85, 0.6, 0.85]);
        if died {
            self.kill_mob(idx);
        }
    }

    fn kill_mob(&mut self, idx: usize) {
        let (pos, xp, loot_n, seed) = {
            let m = &mut self.mobs[idx];
            m.alive = false;
            m.death_t = 0.0;
            m.st = mobs::ST_WANDER;
            ((m.pos.x, world::floor_at(m.pos.x, m.pos.z), m.pos.z), m.xp, m.loot, m.seed)
        };
        let center = V3::new(pos.0, pos.1 + 0.6, pos.2);
        self.player.kills += 1;
        self.gain_xp(xp);
        let n = (loot_n as i32).max(1);
        for k in 0..n {
            let roll = self.rng.f();
            let kind = if roll < 0.14 { 1 } else if roll < 0.62 { 0 } else { 2 };
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let v = self.rng.range(1.2, 3.0);
            self.loot.push(Loot {
                pos: center + V3::new(self.rng.range(-0.3, 0.3), 0.3, self.rng.range(-0.3, 0.3)),
                vel: V3::new(a.cos() * v, 4.0 + self.rng.range(0.0, 2.0) + k as f32, a.sin() * v),
                kind,
                t: 0.0,
                life: 45.0,
                spin: self.rng.range(0.0, 6.0) + seed as f32 * 0.001,
            });
        }
        self.burst(center, 14, [1.0, 0.86, 0.55, 0.85], 6.0, 0.6, 0.26, 6.0, 1.5);
    }

    fn hit_enemy(&mut self, idx: usize, dmg: f32, dir: V2, knock: f32, heavy: f32, col: [f32; 4], crit: bool) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive {
            return;
        }
        let (pos, height, hp_after, died) = {
            let e = &mut self.enemies[idx];
            let rolled = (dmg + 0.5).floor().max(1.0);
            e.hp -= rolled;
            e.hurt_t = 0.24;
            e.stun_t = e.stun_t.max(0.16 + heavy * 0.10);
            e.knock.x += dir.x * knock / if e.kind == EKind::Brute { 2.2 } else { 1.0 };
            e.knock.y += dir.y * knock / if e.kind == EKind::Brute { 2.2 } else { 1.0 };
            let p = e.pos + V3::new(0.0, e.height * 0.68, 0.0);
            (p, e.height, e.hp, e.hp <= 0.0)
        };
        let _ = height;
        let txt = if crit { format!("{:.0}!", dmg) } else { format!("{:.0}", dmg) };
        self.floater(pos, txt, if crit { [1.0, 0.86, 0.30, 1.0] } else { [1.0, 0.96, 0.88, 1.0] }, crit || heavy > 1.5);
        self.impact_frame(pos, heavy, col);
        let _ = hp_after;
        if died {
            self.kill_enemy(idx);
        }
    }

    fn kill_enemy(&mut self, idx: usize) {
        let (pos, xp, seed, home_dist) = {
            let e = &mut self.enemies[idx];
            e.alive = false;
            e.respawn = 90.0;
            e.chasing = false;
            e.windup = 0.0;
            e.knock = V2::default();
            ((e.pos.x, world::floor_at(e.pos.x, e.pos.z), e.pos.z), e.xp, e.seed, (e.pos.x - e.home.x).hypot(e.pos.z - e.home.y))
        };
        let _ = home_dist;
        let center = V3::new(pos.0, pos.1 + 1.0, pos.2);
        self.player.kills += 1;
        if self.quest == 1 {
            self.quest_kills += 1;
            if self.quest_kills == QUEST_GOAL {
                self.quest = 2;
                self.banner("QUEST COMPLETE", "RETURN TO ELDER MAREN FOR YOUR REWARD");
                self.toast("FIVE GLOOMTUSKS FALLEN - CLAIM YOUR REWARD");
            } else if self.quest_kills < QUEST_GOAL {
                self.toast(format!("GLOOMTUSKS DEFEATED: {}/{}", self.quest_kills.min(QUEST_GOAL), QUEST_GOAL));
            }
        }
        self.gain_xp(xp);
        let n = 1 + ((seed as u32 >> 3) & 1);
        for k in 0..n {
            let roll = self.rng.f();
            let kind = if roll < 0.14 { 1 } else if roll < 0.62 { 0 } else { 2 };
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let v = self.rng.range(1.4, 3.4);
            self.loot.push(Loot {
                pos: center + V3::new(self.rng.range(-0.3, 0.3), 0.4, self.rng.range(-0.3, 0.3)),
                vel: V3::new(a.cos() * v, 5.0 + self.rng.range(0.0, 2.5) + k as f32, a.sin() * v),
                kind,
                t: 0.0,
                life: 45.0,
                spin: self.rng.range(0.0, 6.0),
            });
        }
        self.burst(center, 22, [1.0, 0.82, 0.45, 0.9], 8.0, 0.7, 0.30, 6.0, 2.0);
        self.ring(center.with_y(pos.1 + 0.2), 0.4, 3.2, 0.5, [1.0, 0.86, 0.52, 0.8]);
        self.shake = self.shake.max(0.28);
        self.cam_punch = self.cam_punch.max(0.6);
        self.fov_kick = self.fov_kick.max(-6.0);
        self.hitstop = self.hitstop.max(0.12);
    }

    fn do_interact(&mut self) {
        let Some(it) = self.interact.clone() else { return };
        match it {
            Interact::Elder => {
                self.dialogue_open = true;
                self.cancel_pointers();
            }
            Interact::Rest(name) => {
                self.rest_and_save();
                self.banner("WAYPOINT RESTED", format!("{} RESTORED YOU", name.to_uppercase()));
            }
            Interact::Teleport(name) => {
                let sx = self.spawn.x;
                let sz = self.spawn.z;
                let sy = world::floor_at(sx, sz) + 0.05;
                self.player.pos = V3::new(sx, sy, sz);
                self.player.vel = V3::ZERO;
                self.player.yaw = self.spawn_yaw;
                self.cam_yaw = self.spawn_yaw;
                self.cam_pitch = 0.27;
                self.burst(V3::new(sx, sy + 1.0, sz), 34, [0.55, 1.0, 0.95, 0.9], 6.0, 1.0, 0.28, -1.0, 2.0);
                self.ring(V3::new(sx, sy + 0.2, sz), 0.5, 5.0, 0.7, [0.5, 1.0, 0.95, 0.85]);
                self.shake = self.shake.max(0.2);
                self.banner("TELEPORTED", format!("{} TO DAWNREST", name.to_uppercase()));
                self.toast("TELEPORTED TO DAWNREST");
                if self.sound_on { crate::audio::play(crate::audio::Sound::Teleport); }
            }
        }
    }

    fn rest_and_save(&mut self) {
        let lvl = self.player.lvl;
        self.player.hp = hp_max(lvl);
        self.player.mp = mp_max(lvl);
        self.player.attack = None;
        self.safe_x = self.player.pos.x;
        self.safe_z = self.player.pos.z;
        self.save_now(false);
        self.burst(self.player.pos + V3::new(0.0, 1.2, 0.0), 26, [0.55, 1.0, 0.9, 0.85], 5.0, 0.9, 0.25, -1.0, 1.5);
        self.ring(self.player.pos, 0.5, 4.0, 0.6, [0.5, 1.0, 0.95, 0.8]);
        self.toast("HEALTH AND MANA RESTORED - GAME SAVED");
    }

    fn dialogue_action(&mut self, slot: usize) {
        let actions = self.dialogue_acts();
        let act = if slot == 0 { actions.0 } else { actions.1 };
        match act {
            DialogueAct::Accept => {
                self.quest = 1;
                self.quest_kills = 0;
                self.toast("QUEST ACCEPTED: CLEAR FIVE GLOOMTUSKS");
            }
            DialogueAct::Claim => {
                if self.quest == 2 && self.quest_kills >= QUEST_GOAL {
                    self.quest = 3;
                    self.player.gold += 120;
                    self.player.pots += 2;
                    self.gain_xp(160);
                    self.banner("QUEST COMPLETE", "DAWNREST REWARDS YOU WITH 120 GOLD AND 2 POTIONS");
                    self.toast("REWARD CLAIMED: 120 GOLD, 2 POTIONS");
                    self.burst(self.player.pos + V3::new(0.0, 1.3, 0.0), 34, [1.0, 0.86, 0.4, 0.95], 6.0, 1.0, 0.25, -1.0, 2.0);
                }
            }
            DialogueAct::Rest => {
                self.rest_and_save();
            }
            DialogueAct::Close => {
                self.dialogue_open = false;
            }
        }
    }

    fn dialogue_acts(&self) -> (DialogueAct, DialogueAct) {
        if self.quest == 0 {
            (DialogueAct::Accept, DialogueAct::Close)
        } else if self.quest == 1 && self.quest_kills < QUEST_GOAL {
            (DialogueAct::Rest, DialogueAct::Close)
        } else if self.quest == 2 && self.quest_kills >= QUEST_GOAL {
            (DialogueAct::Claim, DialogueAct::Rest)
        } else {
            (DialogueAct::Rest, DialogueAct::Close)
        }
    }

    pub fn dialogue_title(&self) -> String {
        "ELDER MAREN".to_string()
    }

    pub fn dialogue_role(&self) -> String {
        "KEEPER OF DAWNREST".to_string()
    }

    pub fn dialogue_text(&self) -> String {
        match self.quest {
            0 => "THE GLOOMTUSKS HAVE CROSSED THE WOODS. CLEAR FIVE OF THEM, AND DAWN-REST WILL REWARD YOU.".to_string(),
            1 if self.quest_kills < QUEST_GOAL => format!(
                "{} OF {} GLOOMTUSKS HAVE FALLEN. REST AT THE WAYSTONE WHEN YOU NEED STRENGTH.",
                self.quest_kills.min(QUEST_GOAL),
                QUEST_GOAL
            ),
            2 => "THE RAIDERS ARE BROKEN. TAKE THIS REWARD - YOU HAVE EARNED IT.".to_string(),
            _ => "DAWN-REST IS IN YOUR DEBT, WANDERER. THE WAYSTONE WILL RESTORE YOU WHENEVER YOU RETURN.".to_string(),
        }
    }

    pub fn dialogue_button_labels(&self) -> (String, String) {
        let label = |a: DialogueAct| match a {
            DialogueAct::Accept => "ACCEPT QUEST".to_string(),
            DialogueAct::Claim => "CLAIM REWARD".to_string(),
            DialogueAct::Rest => "REST AND SAVE".to_string(),
            DialogueAct::Close => "CLOSE".to_string(),
        };
        let a = self.dialogue_acts();
        (label(a.0), label(a.1))
    }

    fn use_potion(&mut self) {
        if self.player.dead_t > 0.0 || self.player.potion_cd > 0.0 {
            return;
        }
        let max_hp = hp_max(self.player.lvl);
        if self.player.pots <= 0 {
            self.toast("NO POTIONS - DEFEAT FOES OR REST AT A WAYPOINT");
            return;
        }
        if self.player.hp >= max_hp - 0.5 {
            self.toast("HEALTH IS ALREADY FULL");
            return;
        }
        self.player.pots -= 1;
        let heal = (max_hp * 0.55 + 20.0).min(max_hp - self.player.hp);
        self.player.hp += heal;
        self.player.potion_cd = 0.8;
        let txt = format!("+{:.0}", heal);
        self.floater(self.player.pos + V3::new(0.0, 2.4, 0.0), txt, [0.5, 1.0, 0.62, 1.0], false);
        self.burst(self.player.pos + V3::new(0.0, 1.2, 0.0), 16, [0.45, 1.0, 0.6, 0.8], 3.5, 0.7, 0.2, -2.0, 1.0);
        self.toast("POTION USED");
    }

    fn skill_ready(&mut self, el: usize, si: usize) -> bool {
        let s = ELEMENTS[el].skills[si];
        let slot = SKILL_OFF[el] + si;
        if self.player.sk_cd[slot] > 0.0 {
            self.toast(format!("{} COOLING DOWN", s.name));
            return false;
        }
        if self.player.mp < s.mp {
            self.toast("NOT ENOUGH MP");
            return false;
        }
        if s.super_skill && self.player.lvl < 8 {
            self.toast(format!("{} UNLOCKS AT LEVEL 8", s.name));
            return false;
        }
        true
    }

    fn press_skill(&mut self) {
        if self.dialogue_open || self.player.dead_t > 0.0 || self.charge.is_some() {
            return;
        }
        let el = self.player.el;
        let e = ELEMENTS[el];
        let si = self.player.skill.min(e.skills.len().saturating_sub(1));
        if !self.skill_ready(el, si) {
            return;
        }
        if e.skills[si].charge {
            self.charge = Some((el, si, 0.0));
            // Hold-to-charge casting pose (HTML attack kind 8).
            self.player.attack = Some(Attack { kind: 8, t: 0.0, dur: 1e9, hit_t: 1e9, hit_done: false });
            let c = e.color;
            self.burst(self.player.pos + V3::new(0.0, 0.3, 0.0), 6, [c[0], c[1], c[2], 0.7], 2.5, 0.45, 0.2, -1.0, 0.6);
        } else {
            self.cast_skill();
        }
    }

    fn release_charge(&mut self) {
        let Some((el, si, t)) = self.charge.take() else { return };
        self.player.attack = None;
        if self.dialogue_open || self.player.dead_t > 0.0 {
            return;
        }
        let s = ELEMENTS[el].skills[si];
        let lvl = (1 + (t / 0.42).floor() as i32).clamp(1, 3);
        let cost = if s.id == "doom" {
            s.mp
        } else {
            (s.mp * (1.0 + (lvl - 1) as f32 * 0.4)).round()
        };
        if self.player.mp < cost {
            self.toast("NOT ENOUGH MP");
            return;
        }
        let slot = SKILL_OFF[el] + si;
        self.player.mp -= cost;
        self.player.sk_cd[slot] = s.cd;
        self.player.sk_cd_max[slot] = s.cd;
        self.player.skill_cd = s.cd;
        self.player.skill_cd_max = s.cd;
        // Release thrust pose: both arms snap forward as the charged skill fires.
        self.player.attack = Some(Attack { kind: 11, t: 0.0, dur: 0.38, hit_t: 1e9, hit_done: true });
        self.fire_skill(el, si, lvl);
    }

    /// Cast the selected non-charge skill immediately.
    fn cast_skill(&mut self) {
        if self.dialogue_open || self.player.dead_t > 0.0 {
            return;
        }
        let el = self.player.el;
        let e = ELEMENTS[el];
        let si = self.player.skill.min(e.skills.len().saturating_sub(1));
        let s = e.skills[si];
        if !self.skill_ready(el, si) {
            return;
        }
        let slot = SKILL_OFF[el] + si;
        self.player.mp -= s.mp;
        self.player.sk_cd[slot] = s.cd;
        self.player.sk_cd_max[slot] = s.cd;
        self.player.skill_cd = s.cd;
        self.player.skill_cd_max = s.cd;
        // Instant cast pose: arms thrust out, the body snaps forward and recovers.
        self.player.attack = Some(Attack { kind: 11, t: 0.0, dur: 0.42, hit_t: 1e9, hit_done: true });
        self.fire_skill(el, si, 0);
    }

    fn queue_boom(&mut self, center: V2, delay: f32, radius: f32, dmg: f32, knock: f32, slow: f32, color: [f32; 4], big: f32, style: u8) {
        let gy = world::floor_at(center.x, center.y);
        self.booms.push(Boom { pos: V3::new(center.x, gy + 0.18, center.y), t: delay, radius, dmg, knock, slow, color, big, style });
    }

    fn fire_skill(&mut self, el: usize, si: usize, lvl: i32) {
        let e = ELEMENTS[el];
        let s = e.skills[si];
        let col = [e.color[0], e.color[1], e.color[2], 1.0];
        let pp = self.player.pos;
        if self.sound_on {
            crate::audio::play(crate::audio::Sound::skill(s.id));
        }
        // Aura burst around the caster (HTML MAGIC.fx kind 'aura').
        self.magic_fx.push(MagicFx {
            kind: 0,
            pos: V3::new(pp.x, world::floor_at(pp.x, pp.z) + 0.10, pp.z),
            t: 0.0,
            life: if s.super_skill { 1.6 } else { 0.6 },
            color: col,
            m: if s.super_skill { 1.8 } else { 0.8 },
        });
        let fx = self.player.yaw.sin();
        let fz = self.player.yaw.cos();
        let ahead = |d: f32| V2::new(pp.x + fx * d, pp.z + fz * d);
        let lv = lvl.max(1) as f32;
        // Charge scale: each charge level adds 45% damage.
        let cs = 1.0 + (lv - 1.0) * 0.45;
        if s.super_skill {
            self.cast_super(el, si, lvl.max(1));
            return;
        }
        if s.id == "doom" {
            // Doom: a black hole devours everything near the aim point.
            let c = ahead(8.0 + 4.0 * lv);
            let gy = world::floor_at(c.x, c.y);
            world::add_deform(c.x, c.y, s.radius + lv * 2.0, -(4.0 + lv * 1.5), "doom");
            self.magic_fx.push(MagicFx {
                kind: 1,
                pos: V3::new(c.x, gy, c.y),
                t: 0.0,
                life: 1.6,
                color: [0.35, 0.18, 0.62, 1.0],
                m: 1.6 + lv * 0.5,
            });
            // Pull and damage enemies/mobs toward the hole.
            let r = s.radius + lv * 2.0;
            for e in self.enemies.iter_mut() {
                if !e.alive { continue; }
                let dx = c.x - e.pos.x;
                let dz = c.y - e.pos.z;
                let d = (dx * dx + dz * dz).sqrt();
                if d < r && (e.pos.y - gy).abs() < 6.0 {
                    let pull = (1.0 - d / r).max(0.0) * 18.0;
                    if d > 0.01 {
                        e.pos.x += dx / d * pull * 0.05;
                        e.pos.z += dz / d * pull * 0.05;
                    }
                    e.hp -= s.dmg * cs;
                    if e.hp <= 0.0 { e.alive = false; }
                }
            }
            for m in self.mobs.iter_mut() {
                if !m.alive { continue; }
                let dx = c.x - m.pos.x;
                let dz = c.y - m.pos.z;
                let d = (dx * dx + dz * dz).sqrt();
                if d < r && (m.pos.y - gy).abs() < 6.0 {
                    let pull = (1.0 - d / r).max(0.0) * 18.0;
                    if d > 0.01 {
                        m.pos.x += dx / d * pull * 0.05;
                        m.pos.z += dz / d * pull * 0.05;
                    }
                    m.hp -= s.dmg * cs;
                    if m.hp <= 0.0 { m.alive = false; }
                }
            }
            self.queue_boom(c, 0.0, s.radius + lv * 1.0, s.dmg * cs * 0.6, s.knock * 0.5, 0.0, col, 2.0 + lv * 0.5, 5);
            self.ring(V3::new(c.x, gy + 0.2, c.y), 0.4, s.radius + lv * 2.0, 0.6, col);
            self.flash(e.color, 0.25, 0.4);
            self.shake = self.shake.max(0.6 + lv * 0.15);
            self.impact_frame(V3::new(c.x, gy + 1.0, c.y), 2.0, col);
            return;
        }
        let target = self.nearest_xz(V2::new(pp.x, pp.z), 20.0);
        match (el, si) {
            (0, 0) => {
                // Inferno Meteor: charged fireball lands ahead and blasts a crater.
                let c = ahead(6.0 + 4.0 * lv);
                self.queue_boom(c, 0.10, s.radius + lv * 1.3, s.dmg * cs, s.knock, 0.0, col, 1.0 + lv * 0.35, 1);
                self.ring(V3::new(c.x, world::floor_at(c.x, c.y) + 0.2, c.y), 0.3, s.radius + lv * 1.4, 0.45, col);
            }
            (1, 0) => {
                // Titan Boulder: charged boulder hurled ahead.
                let c = ahead(5.0 + 3.5 * lv);
                self.queue_boom(c, 0.14, s.radius + lv * 1.1, s.dmg * cs, s.knock, 0.0, col, 1.1 + lv * 0.35, 0);
            }
            (2, 0) => {
                // Glacier Orb: charged ice orb that slows.
                let c = ahead(4.0 + 3.0 * lv);
                self.queue_boom(c, 0.10, s.radius + lv * 1.2, s.dmg * cs, s.knock, s.slow + lv, col, 0.9 + lv * 0.3, 2);
            }
            (3, 0) => {
                // Thunder Sphere: charged lightning ball at the nearest foe.
                let c = target.unwrap_or_else(|| ahead(9.0));
                self.queue_boom(c, 0.12, s.radius + lv * 1.0, s.dmg * cs, s.knock, 0.0, col, 1.0 + lv * 0.3, 3);
            }
            (0, 1) => {
                // Flame Nova: a ring of fire pillars bursts out around the caster.
                self.queue_boom(V2::new(pp.x, pp.z), 0.0, s.radius, s.dmg, s.knock, 0.0, col, 1.2, 5);
                let gy = world::floor_at(pp.x, pp.z);
                self.magic_fx.push(MagicFx {
                    kind: 7,
                    pos: V3::new(pp.x, gy + 0.06, pp.z),
                    t: 0.0,
                    life: 0.80,
                    color: [1.0, 0.52, 0.18, 1.0],
                    m: s.radius,
                });
                self.burst(V3::new(pp.x, gy + 0.8, pp.z), 26, [1.0, 0.62, 0.22, 0.9], 7.0, 0.7, 0.3, -1.5, 2.5);
            }
            (1, 1) => {
                // Stone Spikes: stone spikes erupt ahead of the caster.
                let c = ahead(3.2);
                self.queue_boom(c, 0.06, s.radius, s.dmg, s.knock, 0.0, col, 1.2, 5);
                let gy = world::floor_at(c.x, c.y);
                self.magic_fx.push(MagicFx {
                    kind: 4,
                    pos: V3::new(c.x, gy + 0.06, c.y),
                    t: 0.0,
                    life: 1.00,
                    color: [0.85, 0.68, 0.42, 1.0],
                    m: s.radius,
                });
                self.burst(V3::new(c.x, gy + 0.4, c.y), 18, [0.72, 0.56, 0.36, 0.85], 5.0, 0.6, 0.28, 9.0, 2.2);
            }
            (2, 1) => {
                // Frost Nova: ice crystals burst up in a freezing ring.
                let c = V2::new(pp.x, pp.z);
                self.queue_boom(c, 0.0, s.radius, s.dmg, s.knock, s.slow, col, 1.2, 5);
                let gy = world::floor_at(pp.x, pp.z);
                self.magic_fx.push(MagicFx {
                    kind: 5,
                    pos: V3::new(pp.x, gy + 0.06, pp.z),
                    t: 0.0,
                    life: 0.95,
                    color: [0.70, 0.92, 1.0, 1.0],
                    m: s.radius,
                });
                self.burst(V3::new(pp.x, gy + 0.6, pp.z), 22, [0.78, 0.94, 1.0, 0.85], 6.0, 0.7, 0.26, 3.0, 1.8);
            }
            (3, 1) => {
                // Cyclone: a whirling funnel tears at the target.
                let c = target.unwrap_or_else(|| ahead(9.0));
                self.queue_boom(c, 0.08, s.radius, s.dmg, s.knock, 0.0, col, 1.3, 5);
                let gy = world::floor_at(c.x, c.y);
                self.magic_fx.push(MagicFx {
                    kind: 6,
                    pos: V3::new(c.x, gy + 0.05, c.y),
                    t: 0.0,
                    life: 1.25,
                    color: [0.74, 0.62, 1.0, 1.0],
                    m: s.radius,
                });
                self.burst(V3::new(c.x, gy + 0.8, c.y), 16, [0.82, 0.74, 1.0, 0.8], 5.0, 0.8, 0.24, -3.0, 1.0);
            }
            (4, 0) => {
                // Power Slam: both hands crash down, radial ground cracks spread out.
                let c = V2::new(pp.x + fx * 0.8, pp.z + fz * 0.8);
                self.queue_boom(c, 0.0, s.radius, s.dmg, s.knock, 0.0, col, 1.5, 5);
                let gy = world::floor_at(pp.x, pp.z);
                self.magic_fx.push(MagicFx {
                    kind: 8,
                    pos: V3::new(pp.x, gy + 0.06, pp.z),
                    t: 0.0,
                    life: 0.80,
                    color: [1.0, 0.78, 0.36, 1.0],
                    m: s.radius,
                });
                self.player.attack = Some(Attack { kind: 11, t: 0.0, dur: 0.46, hit_t: 1e9, hit_done: true });
                self.impact_frame(V3::new(pp.x, gy + 0.6, pp.z), 1.6, col);
            }
            (4, 1) => {
                // Titan Charge: rush ahead and trample foes along the path.
                let c = [0.80, 0.62, 0.38, 1.0];
                self.player.attack = None;
                self.player.rush_t = 0.60;
                self.player.vel.x = fx * 30.0;
                self.player.vel.z = fz * 30.0;
                self.player.invuln = self.player.invuln.max(0.6);
                self.ring(V3::new(pp.x, world::floor_at(pp.x, pp.z) + 0.15, pp.z), 0.4, 2.6, 0.4, [1.0, 0.78, 0.36, 0.9]);
                for k in 0..3 {
                    let off = 3.0 + k as f32 * 3.5;
                    self.queue_boom(V2::new(pp.x + fx * off, pp.z + fz * off), k as f32 * 0.07, s.radius, s.dmg, s.knock, 0.0, c, 1.0, 5);
                }
                self.shake = self.shake.max(0.4);
            }
            (4, 2) => {
                // Skyfall Fist: leap and crash down ahead with a golden fist.
                if !self.player.fly {
                    self.player.vel.y = 13.0;
                    self.player.on_ground = false;
                }
                let c = ahead(3.5);
                self.queue_boom(c, 0.42, s.radius, s.dmg, s.knock, 0.0, [1.0, 0.80, 0.40, 1.0], 2.0, 4);
            }
            _ => {}
        }
        self.shake = self.shake.max(0.22 + lv * 0.08);
        self.flash(e.color, 0.10 + 0.04 * lv, 0.22);
    }

    fn cast_super(&mut self, el: usize, si: usize, lvl: i32) {
        let e = ELEMENTS[el];
        let s = e.skills[si];
        let pp = self.player.pos;
        let fx = self.cam_yaw.sin();
        let fz = self.cam_yaw.cos();
        self.player.yaw = self.cam_yaw;
        self.player.attack = Some(Attack { kind: 10, t: 0.0, dur: 1.5, hit_t: 1e9, hit_done: true });
        self.banner(s.name, "SUPER SKILL");
        self.shake = self.shake.max(0.85);
        self.flash(e.color, 0.28, 0.4);
        let aim = self.nearest_xz(V2::new(pp.x, pp.z), 24.0).unwrap_or_else(|| V2::new(pp.x + fx * 14.0, pp.z + fz * 14.0));
        let base_col = if el == 4 { [0.80, 0.62, 0.38, 1.0] } else { [e.color[0], e.color[1], e.color[2], 1.0] };
        let lv = lvl.max(1) as f32;
        // Every super has its own cast body style.
        let style = match el {
            0 => 1,
            1 => 6,
            2 => 2,
            3 => 3,
            _ => 4,
        };
        for i in 0..7 {
            let a = i as f32 / 6.0 * std::f32::consts::TAU;
            let xz = if el == 1 {
                V2::new(pp.x + fx * (14.0 + i as f32 * 9.0), pp.z + fz * (14.0 + i as f32 * 9.0))
            } else if el == 2 || el == 4 {
                V2::new(pp.x + a.cos() * 17.0, pp.z + a.sin() * 17.0)
            } else {
                V2::new(aim.x + (self.rng.f() - 0.5) * 24.0, aim.y + (self.rng.f() - 0.5) * 24.0)
            };
            let slow = if el == 2 { 6.0 } else { 0.0 };
            self.queue_boom(xz, 0.35 + i as f32 * 0.16, s.radius + lv * 0.8, s.dmg + lvl as f32 * 12.0, s.knock, slow, base_col, 2.0, style);
        }
        // Super-only set pieces: sky rifts for fire and storm, a giant crystal
        // field for frost and radial ground cracks for strength.
        match el {
            0 | 3 => {
                let gy = world::floor_at(aim.x, aim.y);
                self.magic_fx.push(MagicFx {
                    kind: 9,
                    pos: V3::new(aim.x, gy, aim.y),
                    t: 0.0,
                    life: 2.90,
                    color: [e.color[0], e.color[1], e.color[2], 1.0],
                    m: if el == 0 { 3.4 } else { 3.8 },
                });
            }
            2 => {
                let gy = world::floor_at(pp.x, pp.z);
                self.magic_fx.push(MagicFx {
                    kind: 5,
                    pos: V3::new(pp.x, gy + 0.06, pp.z),
                    t: 0.0,
                    life: 1.50,
                    color: [0.70, 0.92, 1.0, 1.0],
                    m: 9.0,
                });
                self.burst(V3::new(pp.x, gy + 0.7, pp.z), 40, [0.78, 0.94, 1.0, 0.85], 9.0, 1.0, 0.28, 2.0, 2.0);
            }
            _ => {
                let gy = world::floor_at(pp.x, pp.z);
                self.magic_fx.push(MagicFx {
                    kind: 8,
                    pos: V3::new(pp.x, gy + 0.06, pp.z),
                    t: 0.0,
                    life: 1.00,
                    color: [1.0, 0.78, 0.36, 1.0],
                    m: 14.0,
                });
                self.player.attack = Some(Attack { kind: 10, t: 0.0, dur: 1.5, hit_t: 1e9, hit_done: true });
            }
        }
    }

    fn nearest_xz(&self, from: V2, rng: f32) -> Option<V2> {
        let mut best = rng;
        let mut out = None;
        for e in &self.enemies {
            if e.alive {
                let d = (e.pos.x - from.x).hypot(e.pos.z - from.y);
                if d < best {
                    best = d;
                    out = Some(V2::new(e.pos.x, e.pos.z));
                }
            }
        }
        for m in &self.mobs {
            if m.alive {
                let d = (m.pos.x - from.x).hypot(m.pos.z - from.y);
                if d < best {
                    best = d;
                    out = Some(V2::new(m.pos.x, m.pos.z));
                }
            }
        }
        out
    }

    fn lightning(&mut self, center: V2, height: usize) {
        let gy = world::floor_at(center.x, center.y) + 0.18;
        // Jagged bolt from the sky to the impact point, plus a ground flash.
        self.magic_fx.push(MagicFx {
            kind: 3,
            pos: V3::new(center.x, gy, center.y),
            t: 0.0,
            life: 0.50,
            color: [0.78, 0.66, 1.0, 1.0],
            m: height as f32 * 0.85,
        });
        for k in 0..height {
            let y = k as f32 * 0.85;
            let jitter = V3::new(((k * 37) % 7) as f32 * 0.11 - 0.33, 0.0, ((k * 53) % 5) as f32 * 0.14 - 0.28);
            self.particles.push(Particle {
                pos: V3::new(center.x, gy, center.y) + jitter + V3::new(0.0, y, 0.0),
                vel: V3::new(0.0, 2.0, 0.0),
                life: 0.55,
                max_life: 0.55,
                size: 0.42,
                color: [0.92, 0.86, 1.0, 0.95],
                gravity: 0.0,
                drag: 0.0,
            });
        }
    }

    fn update_booms(&mut self, dt: f32) {
        let mut due: Vec<Boom> = Vec::new();
        let mut i = 0;
        while i < self.booms.len() {
            self.booms[i].t -= dt;
            if self.booms[i].t <= 0.0 {
                due.push(self.booms.remove(i));
            } else {
                i += 1;
            }
        }
        for b in due {
            self.explode(b);
        }
    }

    fn explode(&mut self, b: Boom) {
        // Skills reshape the ground: a noise-cut crater with a raised rim and an element mark.
        let mark = boom_mark(b.color);
        let depth = (0.9 + b.radius * 0.42).clamp(1.2, 7.0);
        world::add_deform(b.pos.x, b.pos.z, b.radius * 1.15, -depth, mark);
        if self.sound_on {
            crate::audio::play(crate::audio::Sound::blast(mark));
        }
        let mut hits: Vec<(usize, V2)> = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.alive {
                continue;
            }
            let dx = e.pos.x - b.pos.x;
            let dz = e.pos.z - b.pos.z;
            let d = (dx * dx + dz * dz).sqrt();
            if d <= b.radius + e.radius && (e.pos.y - b.pos.y).abs() < 12.0 {
                let l = d.max(0.01);
                hits.push((i, V2::new(dx / l, dz / l)));
            }
        }
        let mut mob_hits: Vec<(usize, V2)> = Vec::new();
        for (i, m) in self.mobs.iter().enumerate() {
            if !m.alive {
                continue;
            }
            let dx = m.pos.x - b.pos.x;
            let dz = m.pos.z - b.pos.z;
            let d = (dx * dx + dz * dz).sqrt();
            if d <= b.radius + m.rad && (m.pos.y - b.pos.y).abs() < 12.0 {
                let l = d.max(0.01);
                mob_hits.push((i, V2::new(dx / l, dz / l)));
            }
        }
        let dmg = b.dmg * dmg_mul(self.player.lvl);
        let heavy = 1.4 + b.big * 0.45;
        for (i, dir) in hits {
            self.hit_enemy(i, dmg, dir, b.knock, heavy, b.color, b.big > 1.8);
            if i < self.enemies.len() && b.slow > 0.0 {
                self.enemies[i].slow_t = self.enemies[i].slow_t.max(b.slow);
            }
        }
        for (i, dir) in mob_hits {
            self.hit_mob(i, dmg, dir, b.knock);
        }
        let c = b.color;
        // Elemental pillar and shockwave at the blast point.
        self.magic_fx.push(MagicFx {
            kind: 2,
            pos: V3::new(b.pos.x, world::floor_at(b.pos.x, b.pos.z) + 0.06, b.pos.z),
            t: 0.0,
            life: 0.50 + b.big * 0.12,
            color: [c[0], c[1], c[2], 1.0],
            m: b.radius,
        });
        self.ring(b.pos, 0.5, b.radius, 0.42 + b.big * 0.08, [c[0], c[1], c[2], 0.95]);
        self.ring(b.pos + V3::new(0.0, 0.10, 0.0), 0.2, b.radius * 0.72, 0.30 + b.big * 0.06, [1.0, 0.99, 0.82, 0.8]);
        let count = ((18.0 + b.radius * 5.0) * (0.7 + b.big * 0.35)) as usize;
        self.burst(b.pos + V3::new(0.0, 0.5, 0.0), count, [c[0], c[1], c[2], 0.9], 5.0 + b.radius * 0.6, 0.85, 0.3 + b.radius * 0.02, 7.0, 2.0);
        // Style-specific cast aftermath so every skill reads differently on impact.
        match b.style {
            1 => {
                // Fireball: white-hot sparks and rising flame pillars on big blasts.
                self.burst(b.pos + V3::new(0.0, 0.8, 0.0), 14, [1.0, 0.86, 0.44, 0.95], 8.0, 0.8, 0.3, -2.5, 3.5);
                if b.big >= 1.2 {
                    self.magic_fx.push(MagicFx {
                        kind: 7,
                        pos: V3::new(b.pos.x, b.pos.y - 0.12, b.pos.z),
                        t: 0.0,
                        life: 0.72,
                        color: [1.0, 0.52, 0.18, 1.0],
                        m: b.radius * 0.9,
                    });
                }
            }
            2 => {
                // Ice orb: a ring of ice crystals rises from the blast.
                self.magic_fx.push(MagicFx {
                    kind: 5,
                    pos: V3::new(b.pos.x, b.pos.y - 0.12, b.pos.z),
                    t: 0.0,
                    life: 0.92,
                    color: [0.72, 0.93, 1.0, 1.0],
                    m: b.radius * 0.9,
                });
            }
            3 => {
                // Thunder sphere: a sky bolt strikes with the blast.
                self.lightning(V2::new(b.pos.x, b.pos.z), (10.0 + b.big * 4.0) as usize);
            }
            4 => {
                // Golden fist: radial ground cracks and a heavier camera shake.
                self.magic_fx.push(MagicFx {
                    kind: 8,
                    pos: V3::new(b.pos.x, b.pos.y - 0.12, b.pos.z),
                    t: 0.0,
                    life: 0.88,
                    color: [1.0, 0.80, 0.38, 1.0],
                    m: b.radius * 1.05,
                });
                self.shake = self.shake.max(0.55 + b.big * 0.22);
            }
            6 => {
                // Fissure: a jagged ground crack spreads across the blast.
                self.magic_fx.push(MagicFx {
                    kind: 8,
                    pos: V3::new(b.pos.x, b.pos.y - 0.12, b.pos.z),
                    t: 0.0,
                    life: 0.78,
                    color: [c[0], c[1], c[2], 1.0],
                    m: b.radius * 0.95,
                });
            }
            _ => {}
        }
        self.shake = self.shake.max(0.25 + b.big * 0.18);
    }

    fn gain_xp(&mut self, n: i32) {
        if self.player.lvl >= MAXLV {
            return;
        }
        self.player.xp += n;
        let mut leveled = false;
        let mut rank_up = false;
        while self.player.lvl < MAXLV && self.player.xp >= xp_need(self.player.lvl) {
            self.player.xp -= xp_need(self.player.lvl);
            let r0 = rank_idx(self.player.lvl);
            self.player.lvl += 1;
            let r1 = rank_idx(self.player.lvl);
            rank_up |= r1 > r0;
            leveled = true;
        }
        if leveled {
            self.player.hp = hp_max(self.player.lvl);
            self.player.mp = mp_max(self.player.lvl);
            let title = if rank_up { format!("RANK {}", RANKS[rank_idx(self.player.lvl)]) } else { format!("LEVEL {}", self.player.lvl) };
            let sub = if rank_up {
                "RANK UP - DAMAGE AND POWER INCREASED".to_string()
            } else if self.player.lvl >= 8 {
                format!("DAMAGE X{:.2} - SUPER SKILLS UNLOCKED AT 70 MP", dmg_mul(self.player.lvl))
            } else {
                format!("DAMAGE X{:.2} - VITALITY RESTORED", dmg_mul(self.player.lvl))
            };
            self.banner(title, sub);
            self.flash([1.0, 0.86, 0.45], 0.36, 0.6);
            self.ring(self.player.pos + V3::new(0.0, 0.15, 0.0), 0.4, 5.0, 0.7, [1.0, 0.88, 0.5, 0.9]);
            self.burst(self.player.pos + V3::new(0.0, 1.2, 0.0), 40, [1.0, 0.9, 0.55, 0.95], 7.5, 1.0, 0.3, 1.0, 3.0);
            if self.sound_on { crate::audio::play(crate::audio::Sound::Coin); }
            self.save_now(false);
        }
    }

    fn hurt_player(&mut self, dmg: f32, from: Option<V2>, knock: f32) -> bool {
        if self.player.dead_t > 0.0 || self.player.invuln > 0.0 || self.player.dodge_t > 0.0 {
            return false;
        }
        self.player.hp -= dmg;
        self.player.invuln = 0.55;
        self.player.hurt_t = 0.32;
        self.player.last_hurt_t = self.time;
        self.shake = self.shake.max(0.38);
        self.flash([1.0, 0.12, 0.08], 0.40, 0.4);
        if self.sound_on { crate::audio::play(crate::audio::Sound::Hit); }
        if let Some(f) = from {
            let dx = self.player.pos.x - f.x;
            let dz = self.player.pos.z - f.y;
            let l = (dx * dx + dz * dz).sqrt().max(0.01);
            self.player.vel.x += dx / l * knock;
            self.player.vel.z += dz / l * knock;
            if self.player.on_ground {
                self.player.vel.y = 4.2;
                self.player.on_ground = false;
            }
        }
        let txt = format!("-{:.0}", dmg);
        self.floater(self.player.pos + V3::new(0.0, 2.3, 0.0), txt, [1.0, 0.42, 0.42, 1.0], false);
        self.burst(self.player.pos + V3::new(0.0, 1.2, 0.0), 12, [1.0, 0.3, 0.25, 0.8], 5.0, 0.45, 0.22, 6.0, 1.0);
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.player.dead_t = 1.8;
            self.player.deaths += 1;
            if self.sound_on { crate::audio::play(crate::audio::Sound::Death); }
            self.player.attack = None;
            self.player.fly = false;
            self.player.vel = V3::ZERO;
            self.dialogue_open = false;
            self.attack_hold = false;
            self.banner("DEFEATED", "YOU WAKE AT THE LAST WAYPOINT");
        }
        true
    }

    // -----------------------------------------------------------------------
    // Update loop
    // -----------------------------------------------------------------------

    pub fn update(&mut self, dt: f32) {
        let dt = clamp(dt, 0.0, 0.05);
        // FPS counter: count real frames and report every 3 seconds.
        self.fps_frames += 1;
        let fps_elapsed = self.fps_clock.elapsed().as_secs_f32();
        if fps_elapsed >= 3.0 {
            self.fps = (self.fps_frames as f32 / fps_elapsed).round() as u32;
            self.fps_frames = 0;
            self.fps_clock = std::time::Instant::now();
        }
        // Impact-frame hitstop: count down on real time, freeze gameplay time while active.
        self.hitstop = (self.hitstop - dt).max(0.0);
        self.cam_punch = damp(self.cam_punch, 0.0, 10.0, dt);
        self.fov_kick = damp(self.fov_kick, 0.0, 10.0, dt);
        let gdt = if self.hitstop > 0.0 { 0.0 } else { dt };
        self.time += gdt;
        world::set_grass_density(self.grass_density);
        // UI timers run on every screen (real time).
        self.banner_t = (self.banner_t - dt).max(0.0);
        self.flash_t = (self.flash_t - dt).max(0.0);
        for t in self.toasts.iter_mut() {
            t.1 -= dt;
        }
        self.toasts.retain(|t| t.1 > 0.0);

        match self.screen {
            Screen::Title => self.update_title(gdt),
            Screen::Paused => {
                // Camera stays still while paused, but keep transforms valid after a resize.
                self.update_camera(0.0);
            }
            Screen::Playing => self.update_playing(gdt),
        }
        self.sky = world::sky_palette(self.time_of_day);
    }

    fn update_title(&mut self, dt: f32) {
        self.title_angle += dt * 0.055;
        self.time_of_day = 0.44;
        let cx = self.dawn_site.x;
        let cz = self.dawn_site.z;
        let ty = world::height_at(cx, cz) + 6.5;
        self.update_title_camera(cx, ty, cz);
        let mut finish: Option<bool> = None;
        if let Some(p) = &mut self.prerender {
            p.left -= dt;
            if p.left <= 0.0 {
                finish = Some(p.cont);
            }
        }
        if let Some(cont) = finish {
            self.prerender = None;
            if cont {
                self.continue_game();
            } else {
                self.start_new_world();
            }
        }
    }

    fn update_title_camera(&mut self, cx: f32, ty: f32, cz: f32) {
        let target = V3::new(cx, ty, cz);
        let dist = 27.0;
        let a = self.title_angle;
        let eye = target + V3::new(a.sin() * dist, 5.2 + (a * 0.7).sin() * 1.6, a.cos() * dist);
        self.cam_pos = eye;
        self.cam_target = target;
        let aspect = (self.w / self.h.max(1.0)).max(0.2);
        self.proj = Mat4::perspective(56f32.to_radians(), aspect, 0.15, 2600.0);
        self.view = Mat4::look_at(eye, target, V3::UP);
        self.view_proj = self.proj.mul(&self.view);
        self.shake = 0.0;
    }

    fn update_playing(&mut self, dt: f32) {
        if !self.dialogue_open && self.player.dead_t <= 0.0 {
            self.time_of_day = (self.time_of_day + dt / 720.0).rem_euclid(1.0);
        }
        // Timers.
        let slot = self.selected_slot();
        let p = &mut self.player;
        p.invuln = (p.invuln - dt).max(0.0);
        p.hurt_t = (p.hurt_t - dt).max(0.0);
        p.dodge_cd = (p.dodge_cd - dt).max(0.0);
        for c in p.sk_cd.iter_mut() {
            *c = (*c - dt).max(0.0);
        }
        p.skill_cd = p.sk_cd[slot];
        p.skill_cd_max = p.sk_cd_max[slot];
        p.potion_cd = (p.potion_cd - dt).max(0.0);
        p.anim_t += dt;

        if self.player.dead_t > 0.0 {
            self.player.dead_t -= dt;
            self.update_fx(dt);
            if self.player.dead_t <= 0.0 {
                self.respawn_player();
            }
            self.update_interactions();
            self.update_camera(dt);
            return;
        }
        if self.dialogue_open {
            self.update_fx(dt);
            self.update_camera(dt);
            self.update_interactions();
            return;
        }

        self.update_player(dt);
        // Auto-consume an elixir when critically wounded.
        if self.player.elixir > 0 && self.player.potion_cd <= 0.0 && self.player.dead_t <= 0.0 {
            let max_hp = hp_max(self.player.lvl);
            if self.player.hp < max_hp * 0.25 {
                self.player.elixir -= 1;
                self.player.hp = max_hp;
                self.player.mp = mp_max(self.player.lvl);
                self.player.potion_cd = 1.2;
                self.toast("ELIXIR CONSUMED");
                self.flash([0.55, 1.0, 0.9], 0.3, 0.5);
                if self.sound_on { crate::audio::play(crate::audio::Sound::Pickup); }
            }
        }
        if self.dungeon_active {
            let c = self.dungeon_center;
            let p = &mut self.player;
            p.pos.x = p.pos.x.clamp(c.x - 18.0, c.x + 18.0);
            p.pos.z = p.pos.z.clamp(c.y - 18.0, c.y + 18.0);
            // keep on terrain
            let floor = world::floor_at(p.pos.x, p.pos.z);
            if p.pos.y < floor { p.pos.y = floor; }
            // check boss death
            let boss_dead = match self.dungeon_boss {
                Some(i) => i < self.enemies.len() && !self.enemies[i].alive,
                None => true,
            };
            if boss_dead {
                self.dungeon_active = false;
                self.dungeon_boss = None;
                self.player.gold += 200;
                self.player.pots += 1;
                self.banner("DUNGEON CLEARED", "GUARDIAN SLAIN".to_string());
                self.toast("DUNGEON CLEARED: +200 GOLD");
                if self.sound_on { crate::audio::play(crate::audio::Sound::Coin); }
            }
        }
        self.update_enemies(dt);
        self.update_mobs(dt);
        self.update_colossi(dt);
        self.update_booms(dt);
        self.update_projectiles(dt);
        if !self.player.fly && self.player.dodge_t <= 0.0 && self.player.on_ground && self.player.hp < hp_max(self.player.lvl) && self.time - self.player.last_hurt_t > 4.0 {
            self.player.hp = (self.player.hp + dt * 1.3).min(hp_max(self.player.lvl));
        }
        self.update_loot(dt);
        self.update_fx(dt);
        self.update_interactions();
        self.update_region();
        self.update_camera(dt);

        // Minimap cache at 5 Hz.
        self.mini_timer -= dt;
        if self.mini_timer <= 0.0 {
            self.mini_timer = 0.2;
            self.refresh_minimap();
        }

        // Autosave every 12 seconds.
        self.auto_save_t += dt;
        if self.auto_save_enabled && self.auto_save_t >= 12.0 {
            self.auto_save_t = 0.0;
            self.save_now(false);
        }
    }

    fn respawn_player(&mut self) {
        let lvl = self.player.lvl;
        self.player.hp = hp_max(lvl);
        self.player.mp = mp_max(lvl);
        let (sx, sz) = if self.safe_x.is_finite() && self.safe_z.is_finite() {
            (self.safe_x, self.safe_z)
        } else {
            (self.spawn.x, self.spawn.z)
        };
        self.player.pos = V3::new(sx, world::floor_at(sx, sz) + 0.05, sz);
        self.player.vel = V3::ZERO;
        self.player.yaw = self.spawn_yaw;
        self.player.fly = false;
        self.player.on_ground = true;
        self.player.attack = None;
        self.player.invuln = 1.5;
        self.player.gold = (self.player.gold as f32 * 0.85).floor() as i32;
        self.cam_yaw = self.spawn_yaw;
        self.cam_pitch = 0.27;
        self.projectiles.clear();
        for e in self.enemies.iter_mut() {
            if e.alive {
                e.chasing = false;
                e.windup = 0.0;
                if e.pos.dist_xz(self.spawn) < 30.0 {
                    e.alive = false;
                    e.respawn = 25.0;
                }
            }
        }
        self.region_name = None;
        self.last_region = None;
        self.last_dungeon = None;
        self.dungeon_active = false;
        self.dungeon_boss = None;
        self.banner("DAWNREST", "THE WAYSTONE CALLED YOU BACK");
        self.burst(self.player.pos + V3::new(0.0, 1.2, 0.0), 30, [0.55, 1.0, 0.9, 0.85], 5.0, 0.9, 0.25, -1.0, 1.5);
        self.toast("YOU LOST 15 PERCENT OF YOUR GOLD");
        self.save_now(false);
    }

    fn update_player(&mut self, dt: f32) {
        // Hold-to-charge skills grow while held and fire at maximum charge.
        if let Some(c) = self.charge.as_mut() {
            c.2 = (c.2 + dt).min(1.15);
        }
        if self.charge.map(|c| c.2 >= 1.15).unwrap_or(false) {
            self.release_charge();
        }
        // Charge feeding: elemental motes spiral into the caster while a skill charges.
        if let Some((el, _, ct)) = self.charge {
            let tick0 = ((ct - dt).max(0.0) * 14.0).floor();
            let tick1 = (ct * 14.0).floor();
            if tick1 > tick0 && self.particles.len() < self.particle_cap() {
                let ec = ELEMENTS[el].color;
                let p = self.player.pos;
                let gy = world::floor_at(p.x, p.z);
                let a = self.time * 5.2 + tick1 * 1.9;
                let rad = 2.2 - 0.6 * (ct / 1.15);
                let pos = V3::new(p.x + a.cos() * rad, gy + 0.35 + 0.18 * (tick1 % 3.0) as f32, p.z + a.sin() * rad);
                self.particles.push(Particle {
                    pos,
                    vel: V3::new(-(pos.x - p.x) * 2.4, 1.6, -(pos.z - p.z) * 2.4),
                    life: 0.5,
                    max_life: 0.5,
                    size: 0.26,
                    color: [ec[0], ec[1], ec[2], 0.9],
                    gravity: -1.0,
                    drag: 0.6,
                });
            }
        }
        self.player.rush_t = (self.player.rush_t - dt).max(0.0);
        let (w, h) = (self.w, self.h);
        let _ = (w, h);
        let p = &mut self.player;
        p.mp = (p.mp + dt * 3.4).min(mp_max(p.lvl));
        p.anim_t += dt * 0.0; // already advanced in update_playing
        let max_hp = hp_max(p.lvl);
        p.hp = p.hp.min(max_hp);

        // Attack progression.
        if self.player.attack.is_some() {
            let mut hit_now = false;
            let mut finished = false;
            {
                let a = self.player.attack.as_mut().unwrap();
                a.t += dt;
                if !a.hit_done && a.t >= a.hit_t {
                    a.hit_done = true;
                    hit_now = true;
                }
                finished = a.t >= a.dur;
            }
            if hit_now {
                self.do_player_hit();
            }
            if finished {
                self.player.attack = None;
                self.player.combo_start = self.time + 0.05;
                self.player.combo_reset_at = self.time + 0.72;
            }
        }
        if self.attack_hold && self.player.attack.is_none() && self.time >= self.player.combo_start {
            self.try_start_attack();
        }

        // Desired planar velocity.
        let s = ui::ui_scale(self.w, self.h);
        let _ = s;
        let joy = self.joy;
        let cy = self.cam_yaw;
        let f2 = V2::new(cy.sin(), cy.cos());
        // Screen-right in world space (right-handed, Y up).
        let r2 = V2::new(-cy.cos(), cy.sin());
        let wish_xz = f2 * joy.y + r2 * joy.x;
        let jump_held = self.role_button(Btn::Jump);
        let mut landed = false;

        let p = &mut self.player;
        if p.dodge_t > 0.0 {
            p.dodge_t = (p.dodge_t - dt).max(0.0);
            let k = (p.dodge_t / 0.32).clamp(0.0, 1.0);
            let sp = lerp(7.0, 23.0, k);
            p.vel.x = p.dodge_dir.x * sp;
            p.vel.z = p.dodge_dir.y * sp;
            if p.fly {
                p.vel.y = damp(p.vel.y, -1.5, 8.0, dt);
            } else {
                p.vel.y -= 18.0 * dt;
            }
        } else if p.fly {
            let cp = self.cam_pitch;
            let f3 = V3::new(cy.sin() * cp.cos(), -cp.sin(), cy.cos() * cp.cos());
            let want_x = (f3.x * joy.y + r2.x * joy.x) * if p.sprint { 31.0 } else { 22.0 };
            let want_z = (f3.z * joy.y + r2.y * joy.x) * if p.sprint { 31.0 } else { 22.0 };
            let want_y = f3.y * joy.y * if p.sprint { 24.0 } else { 17.0 };
            p.vel.x = damp(p.vel.x, want_x, 4.5, dt);
            p.vel.z = damp(p.vel.z, want_z, 4.5, dt);
            p.vel.y = damp(p.vel.y, want_y, 3.5, dt);
            if jump_held {
                p.vel.y = (p.vel.y + 30.0 * dt).min(11.0);
            }
            // Camera-relative facing.
            let hx = p.vel.x;
            let hz = p.vel.z;
            if hx * hx + hz * hz > 1.0 {
                let target = hx.atan2(hz);
                p.yaw = damp_ang(p.yaw, target, 8.0, dt);
            } else {
                p.yaw = damp_ang(p.yaw, cy, 4.0, dt);
            }
        } else {
            let mut speed = if p.sprint { 10.2 } else { 6.4 };
            if world::height_at(p.pos.x, p.pos.z) < 0.2 {
                speed *= 0.68;
            }
            if p.attack.is_some() {
                speed *= 0.32;
            }
            if self.charge.is_some() {
                speed *= 0.35;
            }
            let want_x = wish_xz.x * speed;
            let want_z = wish_xz.y * speed;
            let accel = if p.on_ground { 15.0 } else { 4.5 };
            p.vel.x = damp(p.vel.x, want_x, accel, dt);
            p.vel.z = damp(p.vel.z, want_z, accel, dt);
            p.vel.y -= 24.0 * dt;
            let wl = wish_xz.x * wish_xz.x + wish_xz.y * wish_xz.y;
            if wl > 0.03 && p.attack.is_none() {
                let target = wish_xz.x.atan2(wish_xz.y);
                p.yaw = damp_ang(p.yaw, target, 11.0, dt);
            }
        }

        // Integrate.
        let mut np = p.pos + p.vel * dt;
        // Push out of settlement structures.
        if p.dodge_t > 16.0 {
            // unreachable: dodge_t counts down; kept for safety
        }
        let cols = world::colliders_near(np.x, np.z);
        for c in &cols {
            let (nx, nz) = c.resolve(np.x, np.z, 0.55);
            np.x = nx;
            np.z = nz;
        }
        if np.x.abs() > 1.0e7 || np.z.abs() > 1.0e7 || !np.x.is_finite() || !np.z.is_finite() {
            np.x = self.spawn.x;
            np.z = self.spawn.z;
            np.y = self.spawn.y;
        }
        let floor_terrain = world::floor_at(np.x, np.z);
        let floor = if p.fly {
            // Allow landing on sky islands when descending into them.
            let hint = np.y.max(floor_terrain + 1.0);
            match world::sky_isle_ground(np.x, np.z, hint) {
                Some(t) if t > floor_terrain => t,
                _ => floor_terrain,
            }
        } else {
            floor_terrain
        };
        // Push out of sky-island interiors while flying (avoid getting stuck).
        if p.fly {
            if let Some((under, top)) = world::sky_isle_span(np.x, np.z, np.y) {
                if np.y > under + 0.2 && np.y < top - 0.2 {
                    np.y = top + 0.5;
                    if p.vel.y < 0.0 {
                        p.vel.y = 0.0;
                    }
                }
            }
        }
        if p.fly {
            if np.y <= floor {
                np.y = floor;
                p.fly = false;
                p.on_ground = true;
                p.vel.y = 0.0;
                landed = true;
            } else {
                p.on_ground = false;
            }
        } else if np.y <= floor {
            np.y = floor;
            p.vel.y = 0.0;
            p.on_ground = true;
        } else {
            p.on_ground = false;
        }
        p.pos = np;
        if landed {
            self.toast("LANDED");
        }
    }

    fn spawn_enemy(&mut self, key: (i32, i32), kind: EKind, home: V2, lvl: i32, seed: i32) {
        let h = world::floor_at(home.x, home.y);
        // HTML GTYPES: fixed goblin stats per type.
        let (hp, dmg, speed, xp, radius, height, range) = match kind {
            EKind::Raider => (48.0, 8.0, 6.2, 18, 0.60, 1.7 * 0.78, 1.9),
            EKind::Brute => (150.0, 22.0, 3.6, 45, 0.80, 1.7 * 1.25, 3.0),
            EKind::Shaman => (62.0, 14.0 * (1.0 + lvl as f32 * 0.03), 3.8, 38, 0.62, 1.7 * 0.88, 20.0),
            EKind::Wisp => (34.0 + 11.0 * lvl as f32, 9.0 + 2.2 * lvl as f32, 4.0, 22 + 6 * lvl, 0.72, 1.55, 24.0),
        };
        self.enemies.push(Enemy {
            key,
            kind,
            pos: V3::new(home.x, if kind == EKind::Wisp { h + 2.7 } else { h }, home.y),
            home,
            yaw: self.rng.range(0.0, std::f32::consts::TAU),
            hp,
            max_hp: hp,
            lvl,
            radius,
            height,
            speed,
            dmg,
            xp,
            alive: true,
            respawn: 0.0,
            atk_cd: self.rng.range(0.0, 1.5),
            windup: 0.0,
            attack_range: range,
            hurt_t: 0.0,
            stun_t: 0.0,
            slow_t: 0.0,
            anim: self.rng.range(0.0, 6.0),
            seed,
            chasing: false,
            knock: V2::default(),
            wander_t: self.rng.range(0.0, 3.0),
            wander_ang: self.rng.range(0.0, std::f32::consts::TAU),
            wander_move: true,
        });
    }

    fn manage_enemies(&mut self, dt: f32) {
        let pp = self.player.pos;
        // Respawn timers and despawn far-away foes.
        for e in self.enemies.iter_mut() {
            if !e.alive {
                e.respawn -= dt;
                if e.respawn <= 0.0 && e.home.x.hypot(e.home.y).is_finite() {
                    let dx = e.home.x - pp.x;
                    let dz = e.home.y - pp.z;
                    if dx * dx + dz * dz < 190.0 * 190.0 {
                        e.alive = true;
                        e.hp = e.max_hp;
                        e.respawn = 0.0;
                        e.chasing = false;
                        e.windup = 0.0;
                        e.atk_cd = 1.0;
                        e.stun_t = 0.0;
                        e.slow_t = 0.0;
                        e.knock = V2::default();
                        e.pos.x = e.home.x;
                        e.pos.z = e.home.y;
                        e.pos.y = world::floor_at(e.home.x, e.home.y) + if e.kind == EKind::Wisp { 2.7 } else { 0.0 };
                    }
                }
            }
        }
        self.enemies.retain(|e| {
            let dx = e.pos.x - pp.x;
            let dz = e.pos.z - pp.z;
            e.alive || dx * dx + dz * dz < 215.0 * 215.0
        });

        const ECELL: f32 = 34.0;
        let pcx = (pp.x / ECELL).floor() as i32;
        let pcz = (pp.z / ECELL).floor() as i32;
        let mut live = self.enemies.iter().filter(|e| e.alive).count();

        // HTML CampMgr: goblin camps activate within 170 m. Each camp holds
        // 4..6 goblins: the first is a brute, every third a shaman, the rest scouts.
        let mut camp_sites: Vec<(f32, f32)> = Vec::new();
        let camps: Vec<(f32, f32, f32, f32)> = world::sites_near(pp.x, pp.z, 260.0)
            .into_iter()
            .filter(|s| s.kind == world::Kind::Camp)
            .map(|s| (s.x, s.z, s.pad_x, s.pad_z))
            .collect();
        for (sx, sz, _, _) in &camps {
            camp_sites.push((*sx, *sz));
            let d = (sx - pp.x).hypot(sz - pp.z);
            if d > 170.0 {
                continue;
            }
            let key = ((sx.round() as i32) * 2 + 1, (sz.round() as i32) * 2 + 1);
            if self.enemies.iter().any(|e| e.key == key) {
                continue;
            }
            if live >= 26 {
                break;
            }
            let h = world::hash2(sx.floor() as i32, sz.floor() as i32, 811);
            let n = 4 + (h * 3.0).floor() as usize;
            let r_world = (sx * sx + sz * sz).sqrt();
            let lvl = (1 + (r_world / 420.0).floor() as i32).clamp(1, 12);
            for k in 0..n {
                if live >= 26 {
                    break;
                }
                let kind = if k == 0 { EKind::Brute } else if k % 3 == 1 { EKind::Shaman } else { EKind::Raider };
                let a = k as f32 / n as f32 * std::f32::consts::TAU + h * 5.0;
                let r = 6.0 + (k % 3) as f32 * 3.0;
                let mut hx = sx + a.cos() * r;
                let mut hz = sz + a.sin() * r;
                if world::height_at(hx, hz) < 1.2 {
                    hx = *sx;
                    hz = *sz;
                }
                let seed = (world::hash2(*sx as i32 + k as i32, *sz as i32, 812) * 1e9) as i32;
                self.spawn_enemy(key, kind, V2::new(hx, hz), lvl, seed);
                live += 1;
            }
        }

        if live >= 26 {
            return;
        }
        let mut candidates: Vec<((i32, i32), EKind, V2, i32, i32)> = Vec::new();
        for dz in -4..=4 {
            for dx in -4..=4 {
                if dx * dx + dz * dz > 19 {
                    continue;
                }
                let cx = pcx + dx;
                let cz = pcz + dz;
                let key = (cx, cz);
                if self.enemies.iter().any(|e| e.key == key) {
                    continue;
                }
                let h0 = world::hash2(cx, cz, 7000);
                if h0 > 0.58 {
                    continue;
                }
                let mut hx = (cx as f32 + 0.18 + 0.64 * world::hash2(cx, cz, 7001)) * ECELL;
                let mut hz = (cz as f32 + 0.18 + 0.64 * world::hash2(cx, cz, 7002)) * ECELL;
                let d2 = (hx - pp.x).powi(2) + (hz - pp.z).powi(2);
                if d2 < 55.0 * 55.0 || d2 > 160.0 * 160.0 {
                    continue;
                }
                // Keep the friendly core of each settlement safe.
                let mut safe = false;
                for s in world::sites_near(hx, hz, 360.0) {
                    let d = (hx - s.x).hypot(hz - s.z);
                    if d < s.clear * 0.66 {
                        safe = true;
                        break;
                    }
                }
                if safe {
                    continue;
                }
                if world::height_at(hx, hz) < 1.4 {
                    // Nudge toward higher ground once.
                    for off in [(9.0, 0.0), (-9.0, 0.0), (0.0, 9.0), (0.0, -9.0)] {
                        if world::height_at(hx + off.0, hz + off.1) >= 1.4 {
                            hx += off.0;
                            hz += off.1;
                            break;
                        }
                    }
                }
                if world::height_at(hx, hz) < 1.1 {
                    continue;
                }
                // Keep the area around goblin camps clear of extra wild goblins.
                if camp_sites.iter().any(|(sx, sz)| (hx - sx).hypot(hz - sz) < 52.0) {
                    continue;
                }
                let hk = world::hash2(cx, cz, 7003);
                // Wild goblin scouts and brutes roam the world; gloom wisps are native to Aetheria.
                let kind = if hk < 0.50 { EKind::Raider } else if hk < 0.70 { EKind::Brute } else if hk < 0.86 { EKind::Wisp } else { EKind::Shaman };
                let r = (hx * hx + hz * hz).sqrt();
                let lvl = (1 + (r / 420.0).floor() as i32).clamp(1, 12);
                let seed = (world::hash2(cx, cz, 7004) * 1e9) as i32;
                candidates.push((key, kind, V2::new(hx, hz), lvl, seed));
            }
        }
        // Spawn closest cells first so the action appears without waiting.
        candidates.sort_by(|a, b| {
            let da = (a.2.x - pp.x).powi(2) + (a.2.y - pp.z).powi(2);
            let db = (b.2.x - pp.x).powi(2) + (b.2.y - pp.z).powi(2);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (key, kind, home, lvl, seed) in candidates.into_iter().take(26usize.saturating_sub(live)) {
            self.spawn_enemy(key, kind, home, lvl, seed);
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        self.manage_enemies(dt);
        let pp = self.player.pos;
        let player_alive = self.player.dead_t <= 0.0;
        let mut melee_hits: Vec<(f32, V2, f32)> = Vec::new();
        let mut shots: Vec<Projectile> = Vec::new();
        let mut n = self.enemies.len();
        let mut i = 0;
        while i < n {
            let mut e = self.enemies[i].clone();
            if !e.alive {
                i += 1;
                continue;
            }
            // Timers.
            e.hurt_t = (e.hurt_t - dt).max(0.0);
            e.stun_t = (e.stun_t - dt).max(0.0);
            e.slow_t = (e.slow_t - dt).max(0.0);
            e.atk_cd = (e.atk_cd - dt).max(0.0);
            e.anim += dt;

            let dx = pp.x - e.pos.x;
            let dz = pp.z - e.pos.z;
            let dist = (dx * dx + dz * dz).sqrt();
            let dy = (pp.y + 1.0) - e.pos.y;
            let aggro_r = match e.kind {
                EKind::Raider => 27.0,
                EKind::Brute => 25.0,
                EKind::Shaman => 30.0,
                EKind::Wisp => 31.0,
            };
            let home_d = (e.pos.x - e.home.x).hypot(e.pos.z - e.home.y);
            if player_alive && dist < aggro_r && dy.abs() < 13.0 && home_d < 52.0 {
                e.chasing = true;
            } else if !player_alive || dist > aggro_r * 1.8 || home_d > 58.0 {
                e.chasing = false;
            }
            let ux = if dist > 0.001 { dx / dist } else { 0.0 };
            let uz = if dist > 0.001 { dz / dist } else { 1.0 };
            let speed = e.speed * if e.slow_t > 0.0 { 0.42 } else { 1.0 };

            if e.windup > 0.0 {
                if e.stun_t <= 0.0 {
                    e.windup -= dt;
                    if e.windup <= 0.0 {
                        match e.kind {
                            EKind::Wisp => {
                                let origin = V3::new(e.pos.x, e.pos.y + 0.25, e.pos.z);
                                let target = V3::new(pp.x, pp.y + 1.15, pp.z);
                                let dir = (target - origin).norm();
                                shots.push(Projectile {
                                    pos: origin + dir * 0.7,
                                    vel: dir * 15.0,
                                    life: 4.0,
                                    dmg: e.dmg,
                                    hostile: true,
                                    color: [0.72, 0.45, 1.0, 0.95],
                                });
                            }
                            EKind::Shaman => {
                                let origin = V3::new(e.pos.x, e.pos.y + 1.35, e.pos.z);
                                let target = V3::new(pp.x, pp.y + 1.15, pp.z);
                                let dir = (target - origin).norm();
                                shots.push(Projectile {
                                    pos: origin + dir * 0.7,
                                    vel: dir * 22.0,
                                    life: 2.4,
                                    dmg: e.dmg,
                                    hostile: true,
                                    color: [0.62, 0.38, 0.95, 0.95],
                                });
                            }
                            EKind::Brute => {
                                // Brute slams a 3.6 m zone 2.2 m ahead.
                                let reach = e.attack_range + 2.2;
                                if player_alive && dist < reach && dy.abs() < 4.0 {
                                    melee_hits.push((e.dmg, V2::new(e.pos.x, e.pos.z), 12.0));
                                }
                            }
                            _ => {
                                if player_alive && dist < e.attack_range + 1.35 && dy.abs() < 3.6 {
                                    melee_hits.push((e.dmg, V2::new(e.pos.x, e.pos.z), 6.0));
                                }
                            }
                        }
                        e.atk_cd = match e.kind {
                            EKind::Raider => 1.1,
                            EKind::Brute => 2.2,
                            EKind::Shaman => 2.4,
                            EKind::Wisp => 2.45,
                        };
                    }
                }
            } else if e.stun_t <= 0.0 {
                if e.chasing {
                    let target_yaw = dx.atan2(dz);
                    e.yaw = damp_ang(e.yaw, target_yaw, 8.0, dt);
                    match e.kind {
                        EKind::Wisp => {
                            let radial = if dist > 10.5 { 1.0 } else if dist < 6.0 { -0.9 } else { 0.0 };
                            let sx = -uz;
                            let sz = ux;
                            e.pos.x += (ux * radial + sx * 0.45) * speed * dt;
                            e.pos.z += (uz * radial + sz * 0.45) * speed * dt;
                            if dist < 23.0 && dist > 2.6 && e.atk_cd <= 0.0 {
                                e.windup = 0.55;
                            }
                        }
                        EKind::Shaman => {
                            // Shaman keeps a 9..17 m range and fires bolts.
                            let radial = if dist > 17.0 { 1.0 } else if dist < 9.0 { -0.9 } else { 0.0 };
                            let sx = -uz;
                            let sz = ux;
                            e.pos.x += (ux * radial + sx * 0.40) * speed * dt;
                            e.pos.z += (uz * radial + sz * 0.40) * speed * dt;
                            if dist < 20.0 && dist > 2.6 && e.atk_cd <= 0.0 {
                                e.windup = 0.8;
                            }
                        }
                        _ => {
                            let reach = e.attack_range - 0.25;
                            if dist > reach {
                                e.pos.x += ux * speed * dt;
                                e.pos.z += uz * speed * dt;
                            }
                            if dist <= e.attack_range && e.atk_cd <= 0.0 {
                                e.windup = match e.kind {
                                    EKind::Brute => 0.8,
                                    EKind::Raider => 0.35,
                                    _ => 0.42,
                                };
                            }
                        }
                    }
                } else {
                    // Wander near home.
                    e.wander_t -= dt;
                    if e.wander_t <= 0.0 {
                        e.wander_t = self.rng.range(2.2, 5.5);
                        e.wander_ang = self.rng.range(0.0, std::f32::consts::TAU);
                        e.wander_move = self.rng.f() < 0.58;
                    }
                    let to_home_x = e.home.x - e.pos.x;
                    let to_home_z = e.home.y - e.pos.z;
                    if to_home_x.hypot(to_home_z) > 9.0 {
                        e.wander_ang = to_home_x.atan2(to_home_z);
                        e.wander_move = true;
                    }
                    if e.wander_move {
                        e.pos.x += e.wander_ang.sin() * e.speed * 0.34 * dt;
                        e.pos.z += e.wander_ang.cos() * e.speed * 0.34 * dt;
                    }
                    e.yaw = damp_ang(e.yaw, e.wander_ang, 3.0, dt);
                }
            }
            // Knockback and leash.
            e.pos.x += e.knock.x * dt;
            e.pos.z += e.knock.y * dt;
            let kd = (1.0 - 7.5 * dt).max(0.0);
            e.knock.x *= kd;
            e.knock.y *= kd;
            let hx = e.pos.x - e.home.x;
            let hz = e.pos.z - e.home.y;
            let hd = hx.hypot(hz);
            if hd > 62.0 {
                e.pos.x = e.home.x + hx / hd * 62.0;
                e.pos.z = e.home.y + hz / hd * 62.0;
                e.chasing = false;
                e.windup = 0.0;
            }
            let floor = world::floor_at(e.pos.x, e.pos.z);
            if e.kind == EKind::Wisp {
                let target_y = floor + 2.7 + (self.time * 2.2 + e.seed as f32 * 0.001).sin() * 0.45;
                e.pos.y = damp(e.pos.y, target_y, 6.0, dt);
            } else {
                e.pos.y = floor;
            }
            self.enemies[i] = e;
            i += 1;
            let _ = &mut n;
        }
        for (dmg, from, knock) in melee_hits {
            self.hurt_player(dmg, Some(from), knock);
        }
        for s in shots {
            if self.projectiles.len() < 40 {
                self.projectiles.push(s);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Wild mobs: the HTML SPECIES system (44 species, land / air / water)
    // -----------------------------------------------------------------------

    fn update_mobs(&mut self, dt: f32) {
        self.mob_manage(dt);
        let pp = self.player.pos;
        let alive = self.player.dead_t <= 0.0;
        let lvl = self.player.lvl;
        let mut rng = self.rng;
        let mut bites: Vec<(f32, V2)> = Vec::new();
        for m in self.mobs.iter_mut() {
            let mut r = || rng.f();
            if let Some(dmg) = mobs::step(m, dt, pp.x, pp.y, pp.z, alive, lvl, &mut r) {
                if alive {
                    bites.push((dmg, V2::new(m.pos.x, m.pos.z)));
                }
            }
        }
        self.rng = rng;
        for (dmg, from) in bites {
            self.hurt_player(dmg, Some(from), 6.0);
        }
    }

    fn mob_manage(&mut self, dt: f32) {
        let max_mobs = self.mob_cap();
        let pp = self.player.pos;
        self.mob_spawn_t -= dt;
        let mut rng = self.rng;
        let mut tries = 0;
        while self.mobs.len() < max_mobs && self.mob_spawn_t <= 0.0 && tries < 3 {
            tries += 1;
            let a = rng.f() * std::f32::consts::TAU;
            let d = 35.0 + rng.f() * 95.0;
            let x = pp.x + a.cos() * d;
            let z = pp.z + a.sin() * d;
            let h = world::height_at(x, z);
            // Most spawns near a settlement are skipped.
            if world::site_clear_at(x, z, 2.0) && rng.f() < 0.8 {
                continue;
            }
            let bi = world::biome_at(x, z, h, 0.0);
            let Some(si) = mobs::pick_species(x, z, h, bi, rng.f()) else { continue };
            let sp = &mobs::SPECIES[si];
            if sp.dom == mobs::LAND && h < 0.6 {
                continue;
            }
            let y = if sp.dom == mobs::WATER {
                (h + 0.8 + rng.f() * 1.5).min(-0.8)
            } else if sp.dom == mobs::AIR {
                h.max(0.0) + if sp.size > 3.0 { 35.0 + rng.f() * 70.0 } else { 6.0 + rng.f() * 45.0 }
            } else {
                h
            };
            let m = mobs::spawn(si, x, z, y, &mut || rng.f());
            let yaw = m.yaw;
            self.mobs.push(m);
            if sp.school {
                for _ in 0..4 {
                    let mut mm = mobs::spawn(si, x + (rng.f() - 0.5) * 4.0, z + (rng.f() - 0.5) * 4.0, y, &mut || rng.f());
                    mm.yaw = yaw;
                    self.mobs.push(mm);
                }
            }
        }
        if self.mob_spawn_t <= 0.0 {
            self.mob_spawn_t = 0.15;
        }
        self.rng = rng;
        let len = self.mobs.len();
        let lod = 170.0 * self.fog_mul();
        self.mobs.retain(|m| {
            let d = (m.pos.x - pp.x).hypot(m.pos.z - pp.z);
            let big = m.sp().size > 3.0;
            let far = d > lod + if big { 100.0 } else { 0.0 };
            let gone = !m.alive && m.death_t > 1.2;
            let crowded = len > max_mobs + 6 && d > 110.0;
            !(far || gone || crowded)
        });
    }

    // -----------------------------------------------------------------------
    // Colossi: the three giant roamers of the HTML world
    // -----------------------------------------------------------------------

    fn update_colossi(&mut self, dt: f32) {
        let t = self.time;
        let pp = self.player.pos;
        for d in colossi::defs_near(pp.x, pp.z) {
            if self.colossi.iter().any(|c| c.def.key == d.key) {
                continue;
            }
            let p = colossi::pose(&d, t + colossi::t0_of(&d));
            let dist = ((p.x - pp.x).powi(2) + (p.z - pp.z).powi(2)).sqrt();
            if dist < d.spawn_range() {
                self.colossi.push(Colossus::new(d));
            }
        }
        let mut rng = self.rng;
        let mut out: Vec<(Colossus, colossi::Fx)> = Vec::with_capacity(self.colossi.len());
        for mut c in self.colossi.drain(..) {
            let fx = colossi::step(&mut c, t, dt, pp.x, pp.y, pp.z, &mut || rng.f());
            out.push((c, fx));
        }
        self.rng = rng;
        for (c, fx) in out {
            if fx.roar.is_some() {
                self.shake = self.shake.max(fx.shake);
            }
            if let Some((pos, v)) = fx.dust {
                let n = (6.0 + 12.0 * v) as usize;
                self.burst(pos, n, [0.72, 0.66, 0.53, 0.9], 5.0, 1.0, 1.4 + v, 3.0, 2.2);
                self.ring(pos.with_y(pos.y + 0.1), 1.0, 8.0 + 6.0 * v, 0.8, [0.85, 0.78, 0.62, 0.55]);
            }
            self.shake = self.shake.max(fx.shake);
            if c.dist <= c.def.keep_range() {
                self.colossi.push(c);
            }
        }
    }

    fn update_projectiles(&mut self, dt: f32) {
        let pp = self.player.pos;
        let mut i = 0;
        while i < self.projectiles.len() {
            let mut p = self.projectiles[i].clone();
            p.pos += p.vel * dt;
            p.life -= dt;
            let mut remove = p.life <= 0.0;
            if p.pos.y < world::floor_at(p.pos.x, p.pos.z) + 0.05 {
                remove = true;
                self.burst(p.pos, 5, [p.color[0], p.color[1], p.color[2], 0.5], 2.0, 0.3, 0.16, 2.0, 0.5);
            }
            if !remove && p.hostile && self.player.dead_t <= 0.0 {
                let d = (p.pos.x - pp.x).powi(2) + (p.pos.z - pp.z).powi(2) + (p.pos.y - (pp.y + 1.0)).powi(2);
                if d < 1.25 * 1.25 {
                    if self.hurt_player(p.dmg, Some(V2::new(p.pos.x, p.pos.z)), 4.0) {
                        remove = true;
                        self.burst(p.pos, 10, [p.color[0], p.color[1], p.color[2], 0.8], 4.0, 0.4, 0.22, 2.0, 0.5);
                    } else if self.player.invuln <= 0.0 && self.player.dodge_t <= 0.0 {
                        remove = true;
                    } else {
                        // Dodged: let it pass without hitting again this frame.
                    }
                }
            }
            if remove {
                self.projectiles.remove(i);
            } else {
                self.projectiles[i] = p;
                i += 1;
            }
        }
    }

    fn update_loot(&mut self, dt: f32) {
        let pp = self.player.pos;
        let mut i = 0;
        while i < self.loot.len() {
            let mut l = self.loot[i].clone();
            l.t += dt;
            l.life -= dt;
            l.spin += dt * 2.4;
            if l.t < 0.85 {
                l.vel.y -= 19.0 * dt;
                l.pos += l.vel * dt;
                let fl = world::floor_at(l.pos.x, l.pos.z) + 0.5;
                if l.pos.y < fl {
                    l.pos.y = fl;
                    l.vel.y = l.vel.y.abs() * 0.28;
                    l.vel.x *= 0.6;
                    l.vel.z *= 0.6;
                }
            } else {
                let target = pp + V3::new(0.0, 1.0, 0.0);
                let d = target - l.pos;
                let dist = d.len();
                if dist > 0.001 {
                    let pull = ((1.0 - dist / 7.0).clamp(0.15, 1.0) * 19.0 * dt).min(dist);
                    l.pos += d * (pull / dist);
                }
            }
            let center = pp + V3::new(0.0, 1.0, 0.0);
            let d = l.pos.dist(center);
            let mut remove = l.life <= 0.0;
            if d < 1.7 && l.t > 0.42 {
                remove = true;
                match l.kind {
                    0 => {
                        let g = 5 + self.rng.range(0.0, 10.0 + self.player.lvl as f32) as i32;
                        self.player.gold += g;
                        self.floater(pp + V3::new(0.0, 2.3, 0.0), format!("+{} GOLD", g), [1.0, 0.84, 0.34, 1.0], false);
                        if self.sound_on { crate::audio::play(crate::audio::Sound::Coin); }
                    }
                    1 => {
                        self.player.pots += 1;
                        self.toast("FOUND A POTION");
                        if self.sound_on { crate::audio::play(crate::audio::Sound::Pickup); }
                    }
                    _ => {
                        let max_mp = mp_max(self.player.lvl);
                        self.player.mp = (self.player.mp + 14.0).min(max_mp);
                        self.gain_xp(3);
                        self.floater(pp + V3::new(0.0, 2.3, 0.0), "+MANA", [0.45, 1.0, 0.72, 1.0], false);
                    }
                }
                let c = match l.kind {
                    0 => [1.0, 0.82, 0.3, 0.8],
                    1 => [1.0, 0.3, 0.4, 0.8],
                    _ => [0.4, 1.0, 0.65, 0.8],
                };
                self.burst(l.pos, 5, c, 2.2, 0.35, 0.16, 1.0, 0.5);
            }
            if remove {
                self.loot.remove(i);
            } else {
                self.loot[i] = l;
                i += 1;
            }
        }
        while self.loot.len() > 56 {
            self.loot.remove(0);
        }
    }

    /// Ribbon trails and small ambient effects (sprint dust, flight sparkles).
    fn update_trails(&mut self, dt: f32) {
        let playing = self.screen == Screen::Playing && self.player.dead_t <= 0.0;
        let pos = self.player.pos;
        let yaw = self.player.yaw;
        let vel = self.player.vel;
        let on_ground = self.player.on_ground;
        let fly = self.player.fly;
        let sprint = self.player.sprint;
        let dodge = self.player.dodge_t > 0.0;
        let rush = self.player.rush_t > 0.0;
        let attack = self.player.attack.as_ref().map(|a| (a.t / a.dur.max(0.01)).clamp(0.0, 1.0));
        let f = V3::new(yaw.sin(), 0.0, yaw.cos());
        let r = V3::new(yaw.cos(), 0.0, -yaw.sin());
        let speed = (vel.x * vel.x + vel.y * vel.y + vel.z * vel.z).sqrt();
        let mut pushed = [false; 5];
        if playing {
            if let Some(at) = attack {
                let ang = -1.55 + 3.1 * at;
                let dir = f * ang.cos() + r * ang.sin();
                let tip = pos + V3::new(0.0, 1.42, 0.0) + dir * 1.35 + f * 0.25;
                self.trails[0].push(tip);
                pushed[0] = true;
            }
            if dodge {
                self.trails[1].push(pos + V3::new(0.0, 0.95, 0.0));
                pushed[1] = true;
            }
            if rush {
                self.trails[4].push(pos + V3::new(0.0, 1.0, 0.0) - f * 0.35);
                pushed[4] = true;
            }
            if fly && sprint && speed > 18.0 {
                let base = pos + V3::new(0.0, 1.15, 0.0) - f * 0.2;
                self.trails[2].push(base - r * 0.55);
                self.trails[3].push(base + r * 0.55);
                pushed[2] = true;
                pushed[3] = true;
            }
            self.ambient_fx_t += dt;
            if self.ambient_fx_t > 0.07 {
                self.ambient_fx_t = 0.0;
                if rush {
                    let pp = pos - f * 0.7 + V3::new(self.rng.range(-0.45, 0.45), 0.15, self.rng.range(-0.45, 0.45));
                    self.burst(pp, 3, [1.0, 0.80, 0.40, 0.8], 3.0, 0.45, 0.3, -1.0, 1.2);
                }
                if on_ground && !fly && sprint && speed > 5.0 {
                    let back = V3::new(vel.x, 0.0, vel.z).norm();
                    let pp = pos - back * 0.35 + r * self.rng.range(-0.25, 0.25) + V3::new(0.0, 0.08, 0.0);
                    self.burst(pp, 2, [0.72, 0.66, 0.52, 0.5], 1.4, 0.5, 0.26, -1.6, 0.5);
                } else if fly && self.particles.len() < self.particle_cap() {
                    let pp = pos + V3::new(self.rng.range(-0.7, 0.7), 1.2 + self.rng.range(-0.3, 0.3), self.rng.range(-0.7, 0.7));
                    self.particles.push(Particle {
                        pos: pp,
                        vel: V3::new(0.0, -0.5, 0.0),
                        life: 0.9,
                        max_life: 0.9,
                        size: 0.15,
                        color: [0.72, 0.90, 1.0, 0.65],
                        gravity: 0.0,
                        drag: 1.0,
                    });
                }
            }
        }
        for i in 0..self.trails.len().min(5) {
            if !pushed[i] {
                self.trails[i].decay(dt);
            }
        }
    }

    fn update_fx(&mut self, dt: f32) {
        for p in self.particles.iter_mut() {
            p.vel.y -= p.gravity * dt;
            let kd = (1.0 - p.drag * dt).max(0.0);
            p.vel.x *= kd;
            p.vel.z *= kd;
            p.pos += p.vel * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for r in self.rings.iter_mut() {
            r.life -= dt;
            let u = 1.0 - (r.life / r.max_life).clamp(0.0, 1.0);
            r.radius = lerp(r.max_radius * 0.15, r.max_radius, smoothstep(0.0, 1.0, u));
        }
        self.rings.retain(|r| r.life > 0.0);
        for fx in self.magic_fx.iter_mut() {
            fx.t += dt;
        }
        self.magic_fx.retain(|fx| fx.t < fx.life);
        if self.magic_fx.len() > 32 {
            let n = self.magic_fx.len() - 32;
            self.magic_fx.drain(0..n);
        }
        self.update_trails(dt);
        for f in self.floaters.iter_mut() {
            f.pos.y += dt * 1.25;
            f.life -= dt;
        }
        self.floaters.retain(|f| f.life > 0.0);
        self.shake = damp(self.shake, 0.0, 9.0, dt);
    }

    fn spawn_dungeon_boss(&mut self, name: String) {
        // Spawn a guardian brute at the ruins center if none nearby.
        let site = world::site_by_name(&name);
        let (sx, sz) = match site {
            Some(s) => (s.x, s.z),
            None => return,
        };
        let nearby = self.enemies.iter().any(|e| e.alive && (e.pos.x - sx).hypot(e.pos.z - sz) < 60.0);
        if nearby {
            return;
        }
        let y = world::floor_at(sx, sz) + 0.05;
        let hp = 150.0 * 3.0;
        let e = Enemy {
            key: (-1, -1),
            kind: EKind::Brute,
            pos: V3::new(sx, y, sz),
            home: V2::new(sx, sz),
            yaw: 0.0,
            hp,
            max_hp: hp,
            lvl: 1,
            radius: 0.80,
            height: 1.7 * 1.25,
            speed: 3.6,
            dmg: 22.0 * 1.6,
            xp: 45 * 4,
            alive: true,
            respawn: 0.0,
            atk_cd: 0.0,
            windup: 0.0,
            attack_range: 3.0,
            hurt_t: 0.0,
            stun_t: 0.0,
            slow_t: 0.0,
            anim: 0.0,
            seed: 1,
            chasing: true,
            knock: V2::default(),
            wander_t: 0.0,
            wander_ang: 0.0,
            wander_move: false,
        };
        let idx = self.enemies.len();
        self.enemies.push(e);
        self.dungeon_active = true;
        self.dungeon_center = V2::new(sx, sz);
        self.dungeon_boss = Some(idx);
        self.banner("DUNGEON SEALED", "DEFEAT THE GUARDIAN".to_string());
        self.toast("DUNGEON GUARDIAN AWAKENS");
    }

    fn update_interactions(&mut self) {
        let pp = self.player.pos;
        let mut found: Option<Interact> = None;
        let d_elder = ((pp.x - self.elder.x).powi(2) + (pp.z - self.elder.y).powi(2)).sqrt();
        if d_elder < 5.6 && (pp.y - world::floor_at(self.elder.x, self.elder.y)).abs() < 4.0 {
            found = Some(Interact::Elder);
        }
        if found.is_none() {
            for s in world::sites_near(pp.x, pp.z, 40.0) {
                let d = ((pp.x - s.pad_x).powi(2) + (pp.z - s.pad_z).powi(2)).sqrt();
                if d < 5.2 {
                    if s.kind == world::Kind::Tree {
                        found = Some(Interact::Teleport(s.name));
                    } else {
                        found = Some(Interact::Rest(s.name));
                    }
                    break;
                }
            }
        }
        self.interact = found;
    }

    fn update_region(&mut self) {
        let pp = self.player.pos;
        let mut name: Option<String> = None;
        let mut kind = "";
        for s in world::sites_near(pp.x, pp.z, 380.0) {
            let d = (pp.x - s.x).hypot(pp.z - s.z);
            if d < s.r * 0.9 {
                name = Some(s.name.clone());
                kind = s.kind.as_str();
                break;
            }
        }
        if name != self.region_name {
            if let Some(n) = &name {
                if self.last_region.as_deref() != Some(n.as_str()) && self.banner_t <= 0.25 {
                    self.banner(n.clone(), kind.to_uppercase());
                }
                self.last_region = Some(n.clone());
                if kind == "ruins" && self.last_dungeon.as_deref() != Some(n.as_str()) {
                    self.last_dungeon = Some(n.clone());
                    self.spawn_dungeon_boss(n.clone());
                }
            }
            self.region_name = name;
        }
    }

    fn update_camera(&mut self, dt: f32) {
        let aspect = (self.w / self.h.max(1.0)).max(0.2);
        if self.screen == Screen::Title {
            let cx = self.dawn_site.x;
            let cz = self.dawn_site.z;
            let ty = world::height_at(cx, cz) + 6.5;
            self.update_title_camera(cx, ty, cz);
            return;
        }
        let p = self.player.pos;
        let target = p + V3::new(0.0, if self.player.fly { 1.7 } else { 2.15 }, 0.0);
        let base_dist = if self.player.fly { 8.4 } else { 7.0 };
        let dist = base_dist * match self.cam_view { 0 => 1.0, 1 => 0.6, 2 => 1.5, _ => 0.35 };
        let cp = self.cam_pitch.clamp(-0.48, 1.18);
        let cy = self.cam_yaw;
        let dir = V3::new(cy.sin() * cp.cos(), -cp.sin(), cy.cos() * cp.cos());
        let mut eye = target - dir * dist;
        let mut min_y = world::height_at(eye.x, eye.z).max(0.35) + 0.85;
        if let Some(t) = world::sky_isle_ground(eye.x, eye.z, eye.y.max(min_y)) {
            if t + 0.85 > min_y {
                min_y = t + 0.85;
            }
        }
        if eye.y < min_y {
            eye.y = min_y;
        }
        if self.shake > 0.001 {
            let s = self.shake;
            let t = self.time;
            eye += V3::new(t.sin() * 0.10 + (t * 1.7 + 1.3).sin() * 0.07, (t * 76.0).sin() * 0.06, (t * 65.0).cos() * 0.08) * s;
        }
        if self.cam_punch.abs() > 0.001 {
            eye += dir * (self.cam_punch * 0.06);
        }
        self.cam_pos = eye;
        self.cam_target = target;
        let fov = (62.0 + self.fov_kick).clamp(45.0, 78.0);
        self.proj = Mat4::perspective(fov.to_radians(), aspect, 0.12, 2600.0);
        self.view = Mat4::look_at(eye, target, V3::UP);
        self.view_proj = self.proj.mul(&self.view);
        let _ = dt;
    }

    fn refresh_minimap(&mut self) {
        let (px, pz) = (self.player.pos.x, self.player.pos.z);
        let span = self.mini_span;
        let n = 11;
        let step = span / n as f32;
        for j in 0..n {
            for i in 0..n {
                let x = px + (i as f32 - (n as f32 - 1.0) * 0.5) * step;
                let z = pz + (j as f32 - (n as f32 - 1.0) * 0.5) * step;
                let h = world::height_at(x, z);
                let col = if h < 0.0 {
                    [0.10, 0.30, 0.52, 1.0]
                } else {
                    let b = world::biome_at(x, z, h, world::slope_at(x, z) * 0.5);
                    let c = world::terrain_color(b, x, z, h, 0.3);
                    let lum = (0.82 + clamp(h / 150.0, 0.0, 0.25)).min(1.15);
                    [(c[0] * lum).min(1.0), (c[1] * lum).min(1.0), (c[2] * lum).min(1.0), 1.0]
                };
                self.mini_cols[j * n + i] = col;
            }
        }
    }

    pub fn minimap_grid_size() -> usize {
        11
    }

    /// Focus point for chunk streaming (camera target on title, player in game).
    pub fn focus_point(&self) -> V3 {
        if self.screen == Screen::Title {
            V3::new(self.dawn_site.x, 0.0, self.dawn_site.z)
        } else {
            self.player.pos
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogueAct {
    Accept,
    Claim,
    Rest,
    Close,
}

pub fn time_label(tod: f32) -> &'static str {
    let t = tod.rem_euclid(1.0);
    if t < 0.20 || t >= 0.84 {
        "NIGHT"
    } else if t < 0.34 {
        "DAWN"
    } else if t < 0.64 {
        "DAY"
    } else if t < 0.76 {
        "GOLDEN HOUR"
    } else {
        "DUSK"
    }
}

/// Parse a save file. Accepts the HTML v2 JSON format and the older Rust v1 text format.
/// Returns None for invalid or partial data.
pub fn parse_save(raw: &str) -> Option<SaveData> {
    let t = raw.trim_start();
    if t.starts_with('{') {
        return parse_save_json(t);
    }
    parse_save_v1(raw)
}

fn parse_save_v1(raw: &str) -> Option<SaveData> {
    let mut s = SaveData::default();
    // Saves before 1.0.4 had no world options: use infinite world and medium isles.
    s.world_size = 3;
    s.isles = 1;
    s.quality = DEFAULT_QUALITY;
    s.tune = preset_tune(DEFAULT_QUALITY);
    s.pre_secs = DEFAULT_PRE_SECS;
    s.auto = true;
    s.sound_on = true;
    s.safe_x = f32::NAN;
    s.safe_z = f32::NAN;
    let mut version = 0;
    let mut has_lvl = false;
    for line in raw.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim();
        match k.trim() {
            "v" => version = v.parse().ok()?,
            "seed" => s.seed = v.parse().unwrap_or(0),
            "size" => s.world_size = v.parse().unwrap_or(3).min(3),
            "isles" => s.isles = v.parse().unwrap_or(1).min(2),
            "lvl" => {
                s.lvl = v.parse().unwrap_or(1);
                has_lvl = true;
            }
            "xp" => s.xp = v.parse().unwrap_or(0),
            "gold" => s.gold = v.parse().unwrap_or(0),
            "pots" => s.pots = v.parse().unwrap_or(0),
            "kills" => s.kills = v.parse().unwrap_or(0),
            "deaths" => s.deaths = v.parse().unwrap_or(0),
            "hp" => s.hp = v.parse().unwrap_or(100.0),
            "mp" => s.mp = v.parse().unwrap_or(60.0),
            "el" => s.el = v.parse().unwrap_or(0),
            "skill" => s.skill = v.parse().unwrap_or(0),
            "x" => s.x = v.parse().unwrap_or(f32::NAN),
            "z" => s.z = v.parse().unwrap_or(f32::NAN),
            "yaw" => s.yaw = v.parse().unwrap_or(0.0),
            "cam_yaw" => s.cam_yaw = v.parse().unwrap_or(0.0),
            "cam_pitch" => s.cam_pitch = v.parse().unwrap_or(0.27),
            "tod" => s.tod = v.parse().unwrap_or(0.42),
            "quest" => s.quest = v.parse().unwrap_or(0),
            "qkills" => s.qkills = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    if version == 1 && has_lvl && s.lvl >= 1 && s.lvl <= MAXLV {
        Some(s)
    } else {
        None
    }
}

pub fn load_from_file(path: &std::path::Path) -> Option<SaveData> {
    let raw = std::fs::read_to_string(path).ok()?;
    parse_save(&raw)
}

// ---------------------------------------------------------------------------
// Small JSON reader for save files (no external crate)
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum JVal {
    Num(f64),
    Str(String),
    Bool(bool),
    Null,
    Arr(Vec<JVal>),
    Obj(Vec<(String, JVal)>),
}

impl JVal {
    fn get(&self, key: &str) -> Option<&JVal> {
        match self {
            JVal::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn num(&self) -> Option<f64> {
        match self {
            JVal::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn str(&self) -> Option<&str> {
        match self {
            JVal::Str(s) => Some(s),
            _ => None,
        }
    }
    fn bool(&self) -> Option<bool> {
        match self {
            JVal::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

struct JParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JParser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn lit(&mut self, word: &str) -> bool {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            true
        } else {
            false
        }
    }
    fn hex4(&mut self) -> Option<u32> {
        let mut n = 0u32;
        for _ in 0..4 {
            let c = *self.b.get(self.i)?;
            let d = match c {
                b'0'..=b'9' => (c - b'0') as u32,
                b'a'..=b'f' => (c - b'a' + 10) as u32,
                b'A'..=b'F' => (c - b'A' + 10) as u32,
                _ => return None,
            };
            n = n * 16 + d;
            self.i += 1;
        }
        Some(n)
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        let mut raw = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => {
                    if !raw.is_empty() {
                        out.push_str(std::str::from_utf8(&raw).ok()?);
                    }
                    return Some(out);
                }
                b'\\' => {
                    if !raw.is_empty() {
                        out.push_str(std::str::from_utf8(&raw).ok()?);
                        raw.clear();
                    }
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    u = 0x10000 + ((u - 0xD800) << 10) + (lo - 0xDC00);
                                }
                            }
                            out.push(char::from_u32(u).unwrap_or('\u{fffd}'));
                        }
                        _ => return None,
                    }
                }
                _ => {
                    if c < 0x20 {
                        return None;
                    }
                    raw.push(c);
                }
            }
        }
    }
    fn value(&mut self, depth: u8) -> Option<JVal> {
        if depth > 8 {
            return None;
        }
        self.ws();
        let c = *self.b.get(self.i)?;
        match c {
            b'{' => {
                self.i += 1;
                let mut m = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(JVal::Obj(m));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    let v = self.value(depth + 1)?;
                    m.push((k, v));
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                Some(JVal::Obj(m))
            }
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(JVal::Arr(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                Some(JVal::Arr(a))
            }
            b'"' => self.string().map(JVal::Str),
            b't' => self.lit("true").then_some(JVal::Bool(true)),
            b'f' => self.lit("false").then_some(JVal::Bool(false)),
            b'n' => self.lit("null").then_some(JVal::Null),
            b'-' | b'0'..=b'9' => {
                let st = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                let txt = std::str::from_utf8(&self.b[st..self.i]).ok()?;
                let n: f64 = txt.parse().ok()?;
                n.is_finite().then_some(JVal::Num(n))
            }
            _ => None,
        }
    }
}

fn parse_save_json(raw: &str) -> Option<SaveData> {
    let mut jp = JParser { b: raw.as_bytes(), i: 0 };
    let v = jp.value(0)?;
    if v.get("v")?.num()? != 2.0 {
        return None;
    }
    let lvl = v.get("lvl")?.num()?;
    if !lvl.is_finite() {
        return None;
    }
    let mut s = SaveData::default();
    // Saves with no world setup use infinite world and medium isles.
    s.world_size = 3;
    s.isles = 1;
    s.quality = DEFAULT_QUALITY;
    s.pre_secs = DEFAULT_PRE_SECS;
    s.auto = true;
    s.sound_on = true;
    s.safe_x = f32::NAN;
    s.safe_z = f32::NAN;
    s.lvl = lvl.trunc() as i32;
    if s.lvl < 1 || s.lvl > MAXLV {
        return None;
    }
    let n = |k: &str| v.get(k).and_then(JVal::num);
    s.xp = n("xp").unwrap_or(0.0) as i32;
    s.gold = n("gold").unwrap_or(0.0) as i32;
    s.pots = n("pots").unwrap_or(0.0) as i32;
    s.kills = n("kills").unwrap_or(0.0) as i32;
    s.deaths = n("deaths").unwrap_or(0.0) as i32;
    s.hp = n("hp").unwrap_or(100.0) as f32;
    s.mp = n("mp").unwrap_or(60.0) as f32;
    s.el = n("el").unwrap_or(0.0).max(0.0) as usize;
    s.skill = n("skill").unwrap_or(0.0).max(0.0) as usize;
    s.x = n("x").map(|x| x as f32).unwrap_or(f32::NAN);
    s.z = n("z").map(|z| z as f32).unwrap_or(f32::NAN);
    s.yaw = n("yaw").unwrap_or(0.0) as f32;
    s.cam_yaw = n("cam").unwrap_or(0.0) as f32;
    s.cam_pitch = n("pitch").unwrap_or(0.27) as f32;
    s.tod = n("tod").unwrap_or(0.42) as f32;
    s.quest = n("q").unwrap_or(0.0).clamp(0.0, 255.0) as u8;
    s.qkills = n("qkills").unwrap_or(0.0).max(0.0) as u32;
            s.elixir = n("elixir").unwrap_or(0.0).max(0.0) as i32;
        // skx: skill cooldowns
        if let Some(vsk) = v.get("skx") {
            if let JVal::Obj(m) = vsk {
                for (k, val) in m {
                    if let (Ok(i), Some(cd)) = (k.parse::<usize>(), val.num()) {
                        if i < SKILL_SLOTS {
                            s.sk_cd[i] = cd as f32;
                        }
                    }
                }
            }
        }
    s.auto = v.get("cyc").and_then(JVal::bool).or_else(|| v.get("auto").and_then(JVal::bool)).unwrap_or(true);
    s.view = n("view").unwrap_or(0.0).clamp(0.0, 3.0) as usize;
    s.sound_on = v.get("snd").and_then(JVal::bool).unwrap_or(true);
    if let Some(safe) = v.get("safe") {
        if let (Some(x), Some(z)) = (safe.get("x").and_then(JVal::num), safe.get("z").and_then(JVal::num)) {
            s.safe_x = x as f32;
            s.safe_z = z as f32;
        }
    }
    if let Some(JVal::Arr(arr)) = v.get("def") {
        for item in arr {
            // Accept the older tuple [x, z, r, depth] and the HTML object {x, z, r, h, t, s}.
            let (x, z, r, d, mark) = if let JVal::Arr(a) = item {
                if a.len() >= 4 {
                    match (a[0].num(), a[1].num(), a[2].num(), a[3].num()) {
                        (Some(x), Some(z), Some(r), Some(d)) => (x as f32, z as f32, r as f32, -(d as f32), "earth"),
                        _ => continue,
                    }
                } else {
                    continue;
                }
            } else {
                let nums = (
                    item.get("x").and_then(JVal::num),
                    item.get("z").and_then(JVal::num),
                    item.get("r").and_then(JVal::num),
                    item.get("h").and_then(JVal::num),
                );
                let (Some(x), Some(z), Some(r), Some(h)) = nums else { continue };
                let mark = match item.get("t").and_then(JVal::str) {
                    Some("fire") => "fire",
                    Some("frost") => "frost",
                    Some("storm") => "storm",
                    Some("doom") => "doom",
                    Some("ether") => "ether",
                    _ => "earth",
                };
                (x as f32, z as f32, r as f32, h as f32, mark)
            };
            if x.is_finite() && z.is_finite() && r > 0.0 && d.is_finite() {
                s.def.push(world::Deform { x, z, r, h: d, t: mark, s: 0 });
            }
        }
    }
    if let Some(q) = v.get("gfx") {
        s.quality = match q.str() {
            Some("low") => 0,
            Some("med") | Some("medium") => 1,
            Some("high") => 2,
            _ => q.num().map(|x| x.clamp(0.0, 2.0) as usize).unwrap_or(DEFAULT_QUALITY),
        };
    }
    s.tune = preset_tune(s.quality);
    if let Some(JVal::Arr(a)) = v.get("tune") {
        let mut t = s.tune;
        for (i, item) in a.iter().take(GFX_ROWS).enumerate() {
            if let Some(n) = item.num() {
                t[i] = n as f32;
            }
        }
        s.tune = clamp_tune(t);
    }
    if let Some(w) = v.get("world") {
        if let Some(seed) = w.get("seedNum").and_then(JVal::num) {
            s.seed = seed.max(0.0) as u32;
        } else if let Some(seed) = w.get("seed").and_then(JVal::str).and_then(|t| t.trim().parse::<f64>().ok()) {
            s.seed = seed.max(0.0) as u32;
        }
        if let Some(size) = w.get("size") {
            s.world_size = match size.str() {
                Some("small") => 0,
                Some("medium") | Some("med") => 1,
                Some("big") => 2,
                Some("infinite") | Some("inf") => 3,
                _ => size.num().map(|x| x.clamp(0.0, 3.0) as usize).unwrap_or(3),
            };
        }
        if let Some(isles) = w.get("isles") {
            s.isles = match isles.str() {
                Some("low") => 0,
                Some("med") | Some("medium") => 1,
                Some("high") => 2,
                _ => isles.num().map(|x| x.clamp(0.0, 2.0) as usize).unwrap_or(1),
            };
        }
        if let Some(pre) = w.get("pre").and_then(JVal::num) {
            let step = ((pre / PRE_STEP as f64).round() as i32) * PRE_STEP;
            s.pre_secs = step.clamp(PRE_MIN, PRE_MAX);
        }
    }
    Some(s)
}

impl Game {
    pub fn build_sky(&self, ui: &mut UiBatch) {
        crate::hud::draw_sky(self, ui);
    }
    pub fn build_ui(&self, ui: &mut UiBatch) {
        crate::hud::draw_ui(self, ui);
    }
}

#[allow(dead_code)]
fn unused(_: BoxCollider, _: V3) {}
