//! Sound events and (on Android) a small AAudio playback backend.

use std::sync::Mutex;

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Jump,
    Shoot,
    Hit,
    Death,
    Coin,
    Teleport,
    Pickup,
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
    use super::Sound;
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
        freq: f32,
        amp: f32,
        decay: f32,
        t: f32,
        dur: f32,
    }

    static mut VOICES: Vec<Voice> = Vec::new();
    static VOICES_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn freq_for(s: Sound) -> f32 {
        match s {
            Sound::Jump => 660.0,
            Sound::Shoot => 440.0,
            Sound::Hit => 220.0,
            Sound::Death => 110.0,
            Sound::Coin => 988.0,
            Sound::Teleport => 523.0,
            Sound::Pickup => 784.0,
        }
    }

    extern "C" fn data_callback(
        _stream: *mut AAudioStream,
        _user_data: *mut c_void,
        audio_data: *mut c_void,
        num_frames: c_int,
    ) -> c_int {
        let out = audio_data as *mut f32;
        let frames = num_frames as usize;
        let channels = 2usize;
        for i in 0..(frames * channels) {
            unsafe { *out.add(i) = 0.0; }
        }
        let queued = super::drain();
        if !queued.is_empty() {
            if let Ok(_g) = VOICES_LOCK.lock() {
                for s in queued {
                    unsafe {
                        VOICES.push(Voice {
                            freq: freq_for(s),
                            amp: 0.25,
                            decay: 4.0,
                            t: 0.0,
                            dur: 0.18,
                        });
                    }
                }
            }
        }
        if let Ok(_g) = VOICES_LOCK.lock() {
            for f in 0..frames {
                let mut sample = 0.0f32;
                let mut i = 0;
                while i < unsafe { VOICES.len() } {
                    let v = unsafe { &mut VOICES[i] };
                    let env = (1.0 - (v.t / v.dur).clamp(0.0, 1.0)).powf(v.decay * 0.25);
                    let val = (v.t * v.freq * std::f32::consts::TAU).sin() * v.amp * env;
                    sample += val;
                    v.t += 1.0 / 44100.0;
                    if v.t >= v.dur {
                        unsafe { VOICES.remove(i); }
                        continue;
                    }
                    i += 1;
                }
                let smp = sample.clamp(-0.9, 0.9);
                unsafe {
                    *out.add(f * channels) = smp;
                    *out.add(f * channels + 1) = smp;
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
