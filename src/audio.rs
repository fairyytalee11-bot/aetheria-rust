//! Sound events and (on Android) a small AAudio playback backend.
//!
//! Magic sound effects use the HTML `SND` layer recipes and the HTML `render()`
//! synthesis (sample by sample, saturated, stereo). The non-magic game sounds
//! (jump, coin, click, ...) are short tonal stand-ins.

use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    // Basic game sounds.
    Jump,
    Shoot,
    Hit,
    Death,
    Coin,
    Teleport,
    Pickup,
    Click,
    // Skill sounds (HTML SND names).
    Meteor,
    Nova,
    Apoc,
    Boulder,
    Spikes,
    Quake,
    Glacier,
    FrostNova,
    Zero,
    Thunder,
    Cyclone,
    Wrath,
    Slam,
    Charge,
    Skyfall,
    Doom,
    // Element blast hits (HTML hit_<element>).
    HitFire,
    HitFrost,
    HitEarth,
    HitStorm,
}

impl Sound {
    /// Skill sound by element skill id.
    pub fn skill(id: &str) -> Sound {
        match id {
            "meteor" => Sound::Meteor,
            "nova" => Sound::Nova,
            "apoc" => Sound::Apoc,
            "boulder" => Sound::Boulder,
            "spikes" => Sound::Spikes,
            "quake" => Sound::Quake,
            "glacier" => Sound::Glacier,
            "frostnova" => Sound::FrostNova,
            "zero" => Sound::Zero,
            "thunder" => Sound::Thunder,
            "cyclone" => Sound::Cyclone,
            "wrath" => Sound::Wrath,
            "slam" => Sound::Slam,
            "charge" => Sound::Charge,
            "skyfall" => Sound::Skyfall,
            "doom" => Sound::Doom,
            _ => Sound::Shoot,
        }
    }
    /// Blast impact sound by terrain mark / element.
    pub fn blast(mark: &str) -> Sound {
        match mark {
            "fire" => Sound::HitFire,
            "frost" => Sound::HitFrost,
            "storm" => Sound::HitStorm,
            _ => Sound::HitEarth,
        }
    }
}

/// The HTML `SND` layer table: `type,args;type,args;...`.
/// n = filtered noise (f0, f1, dur, amp, at, [atk]),
/// b = sine sweep (f0, f1, dur, amp, at), g = gritty sweep (same),
/// k = crackle (rate, dur, amp, at), m = metallic bell (freq, dur, amp, at).
pub fn recipe(s: Sound) -> &'static str {
    match s {
        Sound::Meteor => "n300,5000,.5,.6,0,.45;g240,50,1.2,.4,0;k90,1.4,.5,0",
        Sound::Nova => "n200,9000,.5,.7,0,.4;b110,28,1.6,1,.35;n6000,200,1.4,.8,.35;k200,1.5,.5,.4",
        Sound::Apoc => "g55,45,3,.5,0;n100,3000,1.5,.6,0,1.4;b90,20,3,1.2,1.4;n5000,80,3,1,1.4;k150,3,.7,1.5;b70,20,2,1,2.4",
        Sound::Boulder => "n900,100,1.4,1,0;b80,35,1,.8,0;k60,1.2,1,0",
        Sound::Spikes => "k500,.9,1,0;n4000,300,.3,.8,0;n3500,250,.3,.8,.18;n3000,200,.4,.9,.36;b100,30,.8,1,.36",
        Sound::Quake => "b50,18,4,1.4,0;n250,60,4,1.2,0,.3;k40,4,1,0;g40,30,3,.3,0",
        Sound::Glacier => "m1900,1.6,.5,0;k300,.8,.7,0;n9000,2000,.6,.4,0",
        Sound::FrostNova => "n800,10000,.5,.6,0,.45;m2600,2,.5,.4;m1300,2,.4,.4;b90,30,1,.9,.45;k500,1,.8,.45",
        Sound::Zero => "n9000,200,3,.6,0,.8;m700,3.2,.5,0;g600,30,2.5,.3,0;b60,16,2,1.2,1.6;k400,2,.8,1.6",
        Sound::Thunder => "k900,.5,1,0;n12000,900,.25,1.2,0;b120,25,1.8,1.2,.04;n2500,60,2.6,1,.08",
        Sound::Cyclone => "n200,2200,1.8,.9,0,.8;n2200,200,1.8,.9,1,.8;g70,110,2.8,.2,0",
        Sound::Wrath => "k1500,.4,1.2,0;n14000,1000,.2,1.4,0;b100,18,3.5,1.4,.05;n3000,40,4,1.2,.1;n12000,800,.2,1,.7;k900,.4,1,1.2",
        Sound::Slam => "b140,28,1.1,1.4,0;n3000,100,.6,1,0;k120,.6,.6,0",
        Sound::Charge => "n200,4000,.8,.8,0,.6;g60,240,.9,.4,0;b90,30,.7,1,.6",
        Sound::Skyfall => "g1500,200,.9,.15,0;n500,5000,.9,.5,0,.85;b110,20,2.2,1.5,.9;n5000,80,1.8,1.1,.9;k200,1.6,.8,.9",
        Sound::Doom => "g55,28,6,.5,0;g58,27,6,.5,0;n60,2500,3,.6,0,2.8;b45,16,4,1.3,2.8;m90,5,.4,0;k60,6,.5,0",
        Sound::Hit => "b130,26,1.5,1.3,0;n8000,120,1.4,1,0;k250,1.2,.8,0",
        Sound::HitFire => "n300,2000,1.8,.5,0,.2;k200,2,.6,0",
        Sound::HitFrost => "m2400,1.4,.6,0;k700,.7,1,0",
        Sound::HitEarth => "k80,2,1.2,0;n600,80,2,.8,0",
        Sound::HitStorm => "k1200,.8,1,0;n10000,500,.3,1,0",
        // Short tonal stand-ins for the remaining UI and player sounds.
        Sound::Jump => "b300,620,.16,.22,0",
        Sound::Shoot => "b420,700,.18,.2,0",
        Sound::Death => "g140,50,.6,.32,0",
        Sound::Coin => "m1568,.12,.15,0;m2093,.25,.13,.07",
        Sound::Teleport => "m523,.35,.12,0;m784,.35,.1,.08",
        Sound::Pickup => "m784,.16,.12,0",
        Sound::Click => "m660,.06,.1,0",
    }
}

fn pget(l: &[f32], i: usize) -> f32 {
    l.get(i).copied().unwrap_or(0.0)
}

/// Render one sound recipe into interleaved stereo samples at 44100 Hz.
/// Port of the HTML `render(name)` function.
pub fn render(recipe: &str) -> Vec<f32> {
    const SR: f32 = 44100.0;
    let tau = std::f32::consts::TAU;
    let mut layers: Vec<(char, Vec<f32>)> = Vec::new();
    for part in recipe.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let mut it = part.split(',');
        let ty = it.next().unwrap_or("m").chars().next().unwrap_or('m');
        let nums: Vec<f32> = it.map(|x| x.trim().parse::<f32>().unwrap_or(0.0)).collect();
        layers.push((ty, nums));
    }
    let mut dur = 0.0f32;
    for (ty, l) in &layers {
        let d = match ty {
            'n' => pget(l, 2) + pget(l, 4),
            'b' | 'g' => pget(l, 2) + pget(l, 4),
            'k' => pget(l, 1) + pget(l, 3),
            _ => pget(l, 1) + pget(l, 3),
        };
        dur = dur.max(d);
    }
    let n = (dur * SR).ceil() as usize + 1;
    let mut out = vec![0.0f32; n * 2];
    let mut seed = 0x9E3779B97F4A7C15u64 ^ (recipe.len() as u64).wrapping_mul(0x100000001B3);
    let mut rnd = move || -> f32 {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        ((seed.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32 / 16777216.0) * 2.0 - 1.0
    };
    for ch in 0..2usize {
        let mut d = vec![0.0f32; n];
        for (ty, l) in &layers {
            let noise = *ty == 'n';
            let two = *ty == 'm' || *ty == 'k';
            let len = if noise { pget(l, 2) } else if two { pget(l, 1) } else { pget(l, 2) };
            let at = if noise { pget(l, 4) } else if two { pget(l, 3) } else { pget(l, 4) };
            let amp = if noise { pget(l, 3) } else if two { pget(l, 2) } else { pget(l, 3) };
            let atk = if noise && pget(l, 5) > 0.0 { pget(l, 5) } else { 0.004 };
            let count = (len * SR) as usize;
            let off = (at * SR) as usize;
            let mut ph = 0.0f32;
            let mut lp = 0.0f32;
            let mut pop = 0.0f32;
            for i in 0..count {
                let oi = off + i;
                if oi >= d.len() {
                    break;
                }
                let t = i as f32 / SR;
                let u = i as f32 / count.max(1) as f32;
                let env = (1.0f32).min(t / atk) * (1.0 - u).powf(if noise && atk > 0.2 { 1.0 } else { 2.5 });
                let mut v = 0.0f32;
                match *ty {
                    'n' => {
                        let f0 = pget(l, 0);
                        let f1 = pget(l, 1);
                        let f = f0 * (f1 / f0).powf(u);
                        lp += (1.0 - (-tau * f / SR).exp()) * (rnd() - lp);
                        v = lp * 2.0;
                    }
                    'b' | 'g' => {
                        let f0 = pget(l, 0);
                        let f1 = pget(l, 1);
                        ph += f0 * (f1 / f0).powf(u) * (1.0 + ch as f32 * 0.006) / SR;
                        if *ty == 'b' {
                            v = (tau * ph).sin();
                        } else {
                            let fr = |x: f32| x - x.floor();
                            v = (fr(ph) + fr(ph * 1.012) + fr(ph * 0.5) - 1.5) * (0.8 + 0.2 * (t * 23.0).sin());
                        }
                    }
                    'k' => {
                        if rnd() * 0.5 + 0.5 < pget(l, 0) / SR {
                            pop = rnd();
                        }
                        pop *= 0.985;
                        v = pop * rnd() * 2.0;
                    }
                    _ => {
                        let f = pget(l, 0);
                        for (m, w) in [(1.0f32, 0.5f32), (2.76, 0.3), (5.4, 0.2), (8.93, 0.1)] {
                            v += (tau * f * m * t * (1.0 + ch as f32 * 0.004)).sin() * w * (-t * m).exp();
                        }
                    }
                }
                d[oi] += v * env * amp;
            }
        }
        for i in 0..n {
            let v = (d[i] * 1.6).tanh() * 0.8;
            out[i * 2 + ch] = v;
        }
    }
    out
}

static QUEUE: Mutex<Vec<Sound>> = Mutex::new(Vec::new());

pub fn push(s: Sound) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(s);
        if q.len() > 64 {
            q.remove(0);
        }
    }
}

pub fn drain() -> Vec<Sound> {
    if let Ok(mut q) = QUEUE.lock() {
        std::mem::take(&mut *q)
    } else {
        Vec::new()
    }
}

#[cfg(target_os = "android")]
mod backend {
    use super::{recipe, render, Sound};
    use std::os::raw::{c_int, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};

    static ENABLED: AtomicBool = AtomicBool::new(false);

    type AAudioStreamBuilder = c_void;
    type AAudioStream = c_void;

    #[link(name = "aaudio")]
    extern "C" {
        fn AAudio_createStreamBuilder(builder: *mut *mut AAudioStreamBuilder) -> c_int;
        fn AAudioStreamBuilder_setDirection(builder: *mut AAudioStreamBuilder, direction: c_int) -> c_int;
        fn AAudioStreamBuilder_setSharingMode(builder: *mut AAudioStreamBuilder, mode: c_int) -> c_int;
        fn AAudioStreamBuilder_setPerformanceMode(builder: *mut AAudioStreamBuilder, mode: c_int) -> c_int;
        fn AAudioStreamBuilder_setFormat(builder: *mut AAudioStreamBuilder, format: c_int) -> c_int;
        fn AAudioStreamBuilder_setChannelCount(builder: *mut AAudioStreamBuilder, channels: c_int) -> c_int;
        fn AAudioStreamBuilder_setSampleRate(builder: *mut AAudioStreamBuilder, rate: c_int) -> c_int;
        fn AAudioStreamBuilder_setDataCallback(
            builder: *mut AAudioStreamBuilder,
            cb: extern "C" fn(*mut AAudioStream, *mut c_void, *mut c_void, c_int) -> c_int,
            user_data: *mut c_void,
        ) -> c_int;
        fn AAudioStreamBuilder_openStream(builder: *mut AAudioStreamBuilder, stream: *mut *mut AAudioStream) -> c_int;
        fn AAudioStream_requestStart(stream: *mut AAudioStream) -> c_int;
        fn AAudioStreamBuilder_delete(builder: *mut AAudioStreamBuilder) -> c_int;
    }

    const AAUDIO_DIRECTION_OUTPUT: c_int = 0;
    const AAUDIO_SHARING_MODE_SHARED: c_int = 0;
    const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: c_int = 12;
    const AAUDIO_FORMAT_PCM_FLOAT: c_int = 3;
    const AAUDIO_OK: c_int = 0;
    const AAUDIO_CALLBACK_RESULT_CONTINUE: c_int = 0;

    struct Voice {
        buf: usize,
        pos: usize,
    }

    /// Rendered stereo buffers (lazily filled) and the sounds they belong to.
    static mut BUFS: Vec<Vec<f32>> = Vec::new();
    static mut KEYS: Vec<Sound> = Vec::new();
    static mut ACTIVE: Vec<Voice> = Vec::new();
    static AUDIO_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn buffer_for(s: Sound) -> usize {
        unsafe {
            if let Some(i) = KEYS.iter().position(|k| *k == s) {
                return i;
            }
            BUFS.push(render(recipe(s)));
            KEYS.push(s);
            BUFS.len() - 1
        }
    }

    extern "C" fn data_callback(
        _stream: *mut AAudioStream,
        _user_data: *mut c_void,
        audio_data: *mut c_void,
        num_frames: c_int,
    ) -> c_int {
        let out = audio_data as *mut f32;
        let frames = num_frames.max(0) as usize;
        for i in 0..(frames * 2) {
            unsafe { *out.add(i) = 0.0; }
        }
        let queued = super::drain();
        if !queued.is_empty() {
            if let Ok(_g) = AUDIO_LOCK.lock() {
                for s in queued {
                    let bi = buffer_for(s);
                    unsafe {
                        ACTIVE.push(Voice { buf: bi, pos: 0 });
                        if ACTIVE.len() > 24 {
                            ACTIVE.remove(0);
                        }
                    }
                }
            }
        }
        if let Ok(_g) = AUDIO_LOCK.lock() {
            for f in 0..frames {
                let mut l = 0.0f32;
                let mut r = 0.0f32;
                let mut i = 0;
                while i < unsafe { ACTIVE.len() } {
                    let v = unsafe { &mut ACTIVE[i] };
                    let len = unsafe { BUFS[v.buf].len() / 2 };
                    if v.pos >= len {
                        unsafe { ACTIVE.remove(i); }
                        continue;
                    }
                    unsafe {
                        l += BUFS[v.buf][v.pos * 2];
                        r += BUFS[v.buf][v.pos * 2 + 1];
                    }
                    v.pos += 1;
                    i += 1;
                }
                let l = (l * 0.85).clamp(-0.95, 0.95);
                let r = (r * 0.85).clamp(-0.95, 0.95);
                unsafe {
                    *out.add(f * 2) = l;
                    *out.add(f * 2 + 1) = r;
                }
            }
        }
        AAUDIO_CALLBACK_RESULT_CONTINUE
    }

    pub fn init() {
        unsafe {
            let mut builder: *mut AAudioStreamBuilder = std::ptr::null_mut();
            if AAudio_createStreamBuilder(&mut builder) != AAUDIO_OK || builder.is_null() {
                return;
            }
            AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_OUTPUT);
            AAudioStreamBuilder_setSharingMode(builder, AAUDIO_SHARING_MODE_SHARED);
            AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
            AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
            AAudioStreamBuilder_setChannelCount(builder, 2);
            AAudioStreamBuilder_setSampleRate(builder, 44100);
            AAudioStreamBuilder_setDataCallback(builder, data_callback, std::ptr::null_mut());

            let mut stream: *mut AAudioStream = std::ptr::null_mut();
            if AAudioStreamBuilder_openStream(builder, &mut stream) != AAUDIO_OK || stream.is_null() {
                AAudioStreamBuilder_delete(builder);
                return;
            }
            AAudioStreamBuilder_delete(builder);
            if AAudioStream_requestStart(stream) != AAUDIO_OK {
                return;
            }
            ENABLED.store(true, Ordering::Relaxed);
        }
    }

    pub fn is_enabled() -> bool {
        ENABLED.load(Ordering::Relaxed)
    }
}

#[cfg(target_os = "android")]
pub fn init() {
    backend::init();
}

#[cfg(not(target_os = "android"))]
pub fn init() {}

#[cfg(target_os = "android")]
pub fn play(s: Sound) {
    if backend::is_enabled() {
        push(s);
    }
}

#[cfg(not(target_os = "android"))]
pub fn play(_s: Sound) {}
