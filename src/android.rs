//! Minimal Android NativeActivity glue and EGL setup. No Gradle and no Java code.
//!
//! `ANativeActivity_onCreate` runs on the Java main thread and must return at
//! once. The framework callbacks stay on that main thread, so they only touch
//! shared state under a mutex. All OpenGL ES calls and the frame loop run on a
//! separate game thread that owns the EGL context.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use crate::game::Game;
use crate::render::Renderer;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::PathBuf;
use std::ptr;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[repr(C)]
struct ANativeActivityCallbacks {
    onStart: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    onResume: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    onSaveInstanceState: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut usize) -> *mut c_void>,
    onPause: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    onStop: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    onDestroy: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    onWindowFocusChanged: Option<unsafe extern "C" fn(*mut ANativeActivity, c_int)>,
    onNativeWindowCreated: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut c_void)>,
    onNativeWindowResized: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut c_void)>,
    onNativeWindowRedrawNeeded: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut c_void)>,
    onNativeWindowDestroyed: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut c_void)>,
    onInputQueueCreated: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut c_void)>,
    onInputQueueDestroyed: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut c_void)>,
    onContentRectChanged: Option<unsafe extern "C" fn(*mut ANativeActivity, *const c_void)>,
    onConfigurationChanged: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    onLowMemory: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
}

#[repr(C)]
pub struct ANativeActivity {
    callbacks: *mut ANativeActivityCallbacks,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internalDataPath: *const c_char,
    externalDataPath: *const c_char,
    sdkVersion: c_int,
    instance: *mut c_void,
    assetManager: *mut c_void,
    obbPath: *const c_char,
}

type AInputQueue = c_void;
type AInputEvent = c_void;
type ANativeWindow = c_void;

const AWINDOW_FLAG_KEEP_SCREEN_ON: u32 = 0x80;
const AWINDOW_FLAG_FULLSCREEN: u32 = 0x400;
const AINPUT_EVENT_TYPE_KEY: c_int = 1;
const AINPUT_EVENT_TYPE_MOTION: c_int = 2;
const AKEY_EVENT_ACTION_DOWN: c_int = 0;
const AKEYCODE_BACK: c_int = 4;

#[link(name = "android")]
extern "C" {
    fn ANativeActivity_setWindowFlags(activity: *mut ANativeActivity, addFlags: u32, removeFlags: u32);
    fn ANativeActivity_finish(activity: *mut ANativeActivity);
    fn ANativeWindow_acquire(window: *mut ANativeWindow);
    fn ANativeWindow_release(window: *mut ANativeWindow);
    fn ANativeWindow_getWidth(window: *mut ANativeWindow) -> c_int;
    fn ANativeWindow_getHeight(window: *mut ANativeWindow) -> c_int;
    fn AInputQueue_getEvent(queue: *mut AInputQueue, out_event: *mut *mut AInputEvent) -> c_int;
    fn AInputQueue_preDispatchEvent(queue: *mut AInputQueue, event: *mut AInputEvent) -> c_int;
    fn AInputQueue_finishEvent(queue: *mut AInputQueue, event: *mut AInputEvent, handled: c_int);
    fn AInputEvent_getType(event: *mut AInputEvent) -> c_int;
    fn AMotionEvent_getAction(event: *mut AInputEvent) -> c_int;
    fn AMotionEvent_getPointerCount(event: *mut AInputEvent) -> usize;
    fn AMotionEvent_getPointerId(event: *mut AInputEvent, pointer_index: usize) -> c_int;
    fn AMotionEvent_getX(event: *mut AInputEvent, pointer_index: usize) -> f32;
    fn AMotionEvent_getY(event: *mut AInputEvent, pointer_index: usize) -> f32;
    fn AKeyEvent_getAction(event: *mut AInputEvent) -> c_int;
    fn AKeyEvent_getKeyCode(event: *mut AInputEvent) -> c_int;
}

#[link(name = "log")]
extern "C" {
    fn __android_log_print(prio: c_int, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
}

#[link(name = "EGL")]
extern "C" {
    fn eglGetDisplay(display_id: *mut c_void) -> *mut c_void;
    fn eglInitialize(dpy: *mut c_void, major: *mut c_int, minor: *mut c_int) -> c_int;
    fn eglBindAPI(api: u32) -> c_int;
    fn eglChooseConfig(dpy: *mut c_void, attrib_list: *const c_int, configs: *mut *mut c_void, config_size: c_int, num_config: *mut c_int) -> c_int;
    fn eglCreateWindowSurface(dpy: *mut c_void, config: *mut c_void, win: *mut c_void, attrib_list: *const c_int) -> *mut c_void;
    fn eglCreateContext(dpy: *mut c_void, config: *mut c_void, share_context: *mut c_void, attrib_list: *const c_int) -> *mut c_void;
    fn eglMakeCurrent(dpy: *mut c_void, draw: *mut c_void, read: *mut c_void, ctx: *mut c_void) -> c_int;
    fn eglSwapBuffers(dpy: *mut c_void, surface: *mut c_void) -> c_int;
    fn eglDestroySurface(dpy: *mut c_void, surface: *mut c_void) -> c_int;
    fn eglDestroyContext(dpy: *mut c_void, ctx: *mut c_void) -> c_int;
    fn eglTerminate(dpy: *mut c_void) -> c_int;
    fn eglGetError() -> c_int;
}

const EGL_RED_SIZE: c_int = 0x3024;
const EGL_GREEN_SIZE: c_int = 0x3023;
const EGL_BLUE_SIZE: c_int = 0x3022;
const EGL_ALPHA_SIZE: c_int = 0x3021;
const EGL_DEPTH_SIZE: c_int = 0x3025;
const EGL_SURFACE_TYPE: c_int = 0x3033;
const EGL_WINDOW_BIT: c_int = 0x0004;
const EGL_RENDERABLE_TYPE: c_int = 0x3040;
const EGL_OPENGL_ES2_BIT: c_int = 0x0004;
const EGL_NONE: c_int = 0x3038;
const EGL_OPENGL_ES_API: u32 = 0x30A0;
const EGL_CONTEXT_CLIENT_VERSION: c_int = 0x3098;

pub fn log(msg: &str) {
    if let Ok(c) = std::ffi::CString::new(msg) {
        unsafe {
            __android_log_print(4, b"AETHERIA\0".as_ptr() as *const c_char, b"%s\0".as_ptr() as *const c_char, c.as_ptr());
        }
    }
}

struct Core {
    activity: *mut ANativeActivity,
    window: *mut ANativeWindow,
    queue: *mut AInputQueue,
    egl_display: *mut c_void,
    egl_surface: *mut c_void,
    egl_context: *mut c_void,
    renderer: Option<Renderer>,
    game: Game,
    width: i32,
    height: i32,
    focus: bool,
    paused: bool,
    has_window: bool,
    egl_ready: bool,
    egl_failed: bool,
    quit: bool,
    /// The main thread asks the game thread to drop the current window and waits.
    window_destroy_pending: bool,
    /// The game thread has finished; the main thread may now unload the library.
    exited: bool,
    last_frame: Instant,
    thread: Option<JoinHandle<()>>,
}

// The raw pointers are only used while the activity is alive and all access is
// serialized through the mutex.
unsafe impl Send for Core {}

type Shared = Arc<(Mutex<Core>, Condvar)>;

const CALLBACKS: ANativeActivityCallbacks = ANativeActivityCallbacks {
    onStart: Some(on_start),
    onResume: Some(on_resume),
    onSaveInstanceState: None,
    onPause: Some(on_pause),
    onStop: Some(on_stop),
    onDestroy: Some(on_destroy),
    onWindowFocusChanged: Some(on_window_focus_changed),
    onNativeWindowCreated: Some(on_window_created),
    onNativeWindowResized: Some(on_window_resized),
    onNativeWindowRedrawNeeded: Some(on_window_redraw_needed),
    onNativeWindowDestroyed: Some(on_window_destroyed),
    onInputQueueCreated: Some(on_input_queue_created),
    onInputQueueDestroyed: Some(on_input_queue_destroyed),
    onContentRectChanged: None,
    onConfigurationChanged: None,
    onLowMemory: Some(on_low_memory),
};

unsafe fn shared_from<'a>(activity: *mut ANativeActivity) -> Option<&'a Shared> {
    if activity.is_null() {
        return None;
    }
    let p = (*activity).instance;
    if p.is_null() {
        None
    } else {
        Some(&*(p as *const Shared))
    }
}

fn lock_core<'a>(lock: &'a Mutex<Core>) -> std::sync::MutexGuard<'a, Core> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait_core<'a>(cv: &Condvar, guard: std::sync::MutexGuard<'a, Core>) -> std::sync::MutexGuard<'a, Core> {
    cv.wait(guard).unwrap_or_else(|e| e.into_inner())
}

impl Core {
    /// Create the EGL display, window surface and GLES2 context on the game thread.
    unsafe fn init_egl(&mut self) {
        let dpy = eglGetDisplay(ptr::null_mut());
        let mut major = 0;
        let mut minor = 0;
        if dpy.is_null() || eglInitialize(dpy, &mut major, &mut minor) == 0 {
            log("eglInitialize failed");
            self.egl_failed = true;
            return;
        }
        eglBindAPI(EGL_OPENGL_ES_API);
        let mut cfg: *mut c_void = ptr::null_mut();
        let mut ncfg: c_int = 0;
        let attrs: [c_int; 17] = [
            EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8,
            EGL_DEPTH_SIZE, 24, EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_NONE, 0, 0,
        ];
        let attrs_fallback: [c_int; 17] = [
            EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 0,
            EGL_DEPTH_SIZE, 16, EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_NONE, 0, 0,
        ];
        if eglChooseConfig(dpy, attrs.as_ptr(), &mut cfg, 1, &mut ncfg) == 0 || ncfg == 0 {
            cfg = ptr::null_mut();
            ncfg = 0;
            eglChooseConfig(dpy, attrs_fallback.as_ptr(), &mut cfg, 1, &mut ncfg);
        }
        if ncfg == 0 || cfg.is_null() {
            log(&format!("eglChooseConfig failed: 0x{:x}", eglGetError()));
            eglTerminate(dpy);
            self.egl_failed = true;
            return;
        }
        let surf = eglCreateWindowSurface(dpy, cfg, self.window as *mut c_void, ptr::null());
        if surf.is_null() {
            log(&format!("eglCreateWindowSurface failed: 0x{:x}", eglGetError()));
            eglTerminate(dpy);
            self.egl_failed = true;
            return;
        }
        let ctx_attrs: [c_int; 3] = [EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE];
        let ctx = eglCreateContext(dpy, cfg, ptr::null_mut(), ctx_attrs.as_ptr());
        if ctx.is_null() || eglMakeCurrent(dpy, surf, surf, ctx) == 0 {
            log(&format!("eglCreateContext/MakeCurrent failed: 0x{:x}", eglGetError()));
            if !ctx.is_null() {
                eglDestroyContext(dpy, ctx);
            }
            eglDestroySurface(dpy, surf);
            eglTerminate(dpy);
            self.egl_failed = true;
            return;
        }
        self.egl_display = dpy;
        self.egl_surface = surf;
        self.egl_context = ctx;
        match Renderer::new() {
            Ok(r) => {
                self.renderer = Some(r);
                self.egl_ready = true;
                self.last_frame = Instant::now();
                log(&format!("window attached: {}x{}", self.width, self.height));
            }
            Err(e) => {
                log(&format!("renderer init failed: {e}"));
                self.renderer = None;
                eglMakeCurrent(dpy, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
                eglDestroyContext(dpy, ctx);
                eglDestroySurface(dpy, surf);
                eglTerminate(dpy);
                self.egl_display = ptr::null_mut();
                self.egl_surface = ptr::null_mut();
                self.egl_context = ptr::null_mut();
                self.egl_failed = true;
            }
        }
    }

    /// Release GL objects, the EGL surface/context and the native window.
    /// Always called on the game thread, which owns the EGL context.
    unsafe fn destroy_graphics(&mut self) {
        self.renderer = None;
        self.egl_ready = false;
        if !self.egl_display.is_null() {
            eglMakeCurrent(self.egl_display, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            if !self.egl_context.is_null() {
                eglDestroyContext(self.egl_display, self.egl_context);
            }
            if !self.egl_surface.is_null() {
                eglDestroySurface(self.egl_display, self.egl_surface);
            }
            eglTerminate(self.egl_display);
        }
        self.egl_context = ptr::null_mut();
        self.egl_surface = ptr::null_mut();
        self.egl_display = ptr::null_mut();
        if !self.window.is_null() {
            ANativeWindow_release(self.window);
            self.window = ptr::null_mut();
        }
        self.has_window = false;
    }

    unsafe fn drain_input(&mut self) {
        if self.queue.is_null() {
            return;
        }
        loop {
            let mut ev: *mut AInputEvent = ptr::null_mut();
            let r = AInputQueue_getEvent(self.queue, &mut ev);
            if r < 0 || ev.is_null() {
                break;
            }
            if AInputQueue_preDispatchEvent(self.queue, ev) != 0 {
                continue;
            }
            let handled = self.handle_event(ev);
            AInputQueue_finishEvent(self.queue, ev, if handled { 1 } else { 0 });
            if self.quit {
                break;
            }
        }
    }

    unsafe fn handle_event(&mut self, ev: *mut AInputEvent) -> bool {
        let ty = AInputEvent_getType(ev);
        if ty == AINPUT_EVENT_TYPE_MOTION {
            let action = AMotionEvent_getAction(ev);
            let masked = action & 0xFF;
            let idx = ((action >> 8) & 0xFF) as usize;
            let count = AMotionEvent_getPointerCount(ev).min(10);
            match masked {
                0 | 5 => {
                    // DOWN or POINTER_DOWN
                    let id = AMotionEvent_getPointerId(ev, idx) as i64;
                    let x = AMotionEvent_getX(ev, idx);
                    let y = AMotionEvent_getY(ev, idx);
                    self.game.pointer_down(id, x, y);
                }
                2 => {
                    for i in 0..count {
                        let id = AMotionEvent_getPointerId(ev, i) as i64;
                        let x = AMotionEvent_getX(ev, i);
                        let y = AMotionEvent_getY(ev, i);
                        self.game.pointer_move(id, x, y);
                    }
                }
                1 | 6 => {
                    // UP or POINTER_UP
                    let id = AMotionEvent_getPointerId(ev, idx) as i64;
                    self.game.pointer_up(id);
                }
                3 => self.game.cancel_pointers(),
                _ => {}
            }
            true
        } else if ty == AINPUT_EVENT_TYPE_KEY {
            let code = AKeyEvent_getKeyCode(ev);
            let action = AKeyEvent_getAction(ev);
            if code == AKEYCODE_BACK {
                if action == AKEY_EVENT_ACTION_DOWN {
                    let quit = self.game.on_back();
                    if quit {
                        self.quit = true;
                        if !self.activity.is_null() {
                            ANativeActivity_finish(self.activity);
                        }
                    }
                }
                true
            } else {
                false
            }
        } else {
            false
        }
    }
}

/// The game thread: owns the EGL context and every OpenGL ES call.
fn game_thread(shared: Shared) {
    let (lock, cv) = &*shared;
    // Adaptive internal render scale. The scene is drawn at this fraction of the screen
    // resolution and upscaled; it follows the 3-second FPS counter so slow frames lower it
    // and fast frames raise it again.
    let mut render_scale = 0.85f32;
    loop {
        let mut guard = lock_core(lock);
        let c = &mut *guard;

        // The main thread blocks in onNativeWindowDestroyed until this completes,
        // so the native window is never touched after that callback returns.
        if c.window_destroy_pending {
            unsafe { c.destroy_graphics() };
            c.window_destroy_pending = false;
            cv.notify_all();
        }
        if c.quit {
            break;
        }

        let mut drew = false;
        if c.has_window && c.focus && !c.paused && !c.egl_failed {
            if !c.egl_ready {
                unsafe { c.init_egl() };
            }
            if c.egl_ready {
                unsafe { c.drain_input() };
                if c.quit {
                    break;
                }
                let now = Instant::now();
                let mut dt = now.duration_since(c.last_frame).as_secs_f32();
                c.last_frame = now;
                if dt > 0.1 {
                    dt = 0.1;
                }
                let w = c.width.max(1) as f32;
                let h = c.height.max(1) as f32;
                c.game.resize(w, h);
                c.game.update(dt.min(0.05));
                if c.game.fps > 0 {
                    let fps = c.game.fps as f32;
                    if fps < 50.0 {
                        render_scale = (render_scale - 0.10).max(0.50);
                    } else if fps >= 57.0 {
                        render_scale = (render_scale + 0.05).min(1.0);
                    }
                }
                if let Some(r) = c.renderer.as_mut() {
                    r.render(&c.game, c.width, c.height, render_scale);
                }
                if c.egl_ready && c.has_window && !c.window_destroy_pending {
                    unsafe {
                        eglSwapBuffers(c.egl_display, c.egl_surface);
                    }
                }
                drew = true;
            }
        }

        if c.quit {
            break;
        }
        if drew {
            let target = Duration::from_millis(16);
            let spent = c.last_frame.elapsed();
            if spent < target {
                let _ = cv.wait_timeout(guard, target - spent);
            }
        } else {
            let _ = cv.wait_timeout(guard, Duration::from_millis(30));
        }
    }

    // Final cleanup. Release the window and wake any callback that is waiting.
    let mut guard = lock_core(lock);
    let c = &mut *guard;
    unsafe { c.destroy_graphics() };
    c.window_destroy_pending = false;
    c.exited = true;
    cv.notify_all();
}

// ---------------------------------------------------------------------------
// Framework callbacks (all on the Java main thread)
// ---------------------------------------------------------------------------

unsafe extern "C" fn on_start(_a: *mut ANativeActivity) {}

unsafe extern "C" fn on_stop(_a: *mut ANativeActivity) {}

unsafe extern "C" fn on_low_memory(_a: *mut ANativeActivity) {
    log("low memory warning");
}

unsafe extern "C" fn on_resume(a: *mut ANativeActivity) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        c.paused = false;
        c.last_frame = Instant::now();
        cv.notify_all();
    }
}

unsafe extern "C" fn on_pause(a: *mut ANativeActivity) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        c.paused = true;
        c.game.on_os_pause();
        cv.notify_all();
    }
}

unsafe extern "C" fn on_destroy(a: *mut ANativeActivity) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let handle = {
            let mut c = lock_core(lock);
            c.quit = true;
            cv.notify_all();
            while !c.exited {
                c = wait_core(cv, c);
            }
            c.thread.take()
        };
        // Join before returning: the framework unloads the native library after this callback.
        if let Some(h) = handle {
            let _ = h.join();
        }
        log("AETHERIA native activity destroyed");
    }
}

unsafe extern "C" fn on_window_focus_changed(a: *mut ANativeActivity, has_focus: c_int) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        c.focus = has_focus != 0;
        if c.focus {
            c.last_frame = Instant::now();
        } else {
            c.game.on_os_pause();
        }
        cv.notify_all();
    }
}

unsafe extern "C" fn on_window_created(a: *mut ANativeActivity, window: *mut c_void) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        if c.quit || c.exited {
            return;
        }
        let win = window as *mut ANativeWindow;
        if win.is_null() {
            return;
        }
        if c.has_window && c.window == win {
            return;
        }
        // Normally the old window is destroyed first; if not, have the game thread drop it.
        if c.has_window || !c.window.is_null() {
            c.window_destroy_pending = true;
            cv.notify_all();
            while c.window_destroy_pending && !c.exited {
                c = wait_core(cv, c);
            }
            if c.quit || c.exited {
                return;
            }
        }
        ANativeWindow_acquire(win);
        let w = ANativeWindow_getWidth(win).max(1);
        let h = ANativeWindow_getHeight(win).max(1);
        c.window = win;
        c.width = w;
        c.height = h;
        c.has_window = true;
        c.egl_ready = false;
        c.egl_failed = false;
        c.game.resize(w as f32, h as f32);
        c.last_frame = Instant::now();
        cv.notify_all();
    }
}

unsafe extern "C" fn on_window_resized(a: *mut ANativeActivity, window: *mut c_void) {
    if let Some(sh) = shared_from(a) {
        let (lock, _cv) = &**sh;
        let mut c = lock_core(lock);
        let win = window as *mut ANativeWindow;
        if win.is_null() || c.window != win || c.exited {
            return;
        }
        let w = ANativeWindow_getWidth(win).max(1);
        let h = ANativeWindow_getHeight(win).max(1);
        c.width = w;
        c.height = h;
        c.game.resize(w as f32, h as f32);
    }
}

unsafe extern "C" fn on_window_redraw_needed(_a: *mut ANativeActivity, _window: *mut c_void) {}

unsafe extern "C" fn on_window_destroyed(a: *mut ANativeActivity, window: *mut c_void) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        let win = window as *mut ANativeWindow;
        if c.window == win && c.has_window && !c.exited {
            c.window_destroy_pending = true;
            cv.notify_all();
            while c.window_destroy_pending && !c.exited {
                c = wait_core(cv, c);
            }
        }
    }
}

unsafe extern "C" fn on_input_queue_created(a: *mut ANativeActivity, queue: *mut c_void) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        let q = queue as *mut AInputQueue;
        if c.queue != q && !c.queue.is_null() {
            c.game.cancel_pointers();
        }
        c.queue = q;
        cv.notify_all();
    }
}

unsafe extern "C" fn on_input_queue_destroyed(a: *mut ANativeActivity, queue: *mut c_void) {
    if let Some(sh) = shared_from(a) {
        let (lock, cv) = &**sh;
        let mut c = lock_core(lock);
        if c.queue == queue as *mut AInputQueue {
            c.queue = ptr::null_mut();
            c.game.cancel_pointers();
        }
        cv.notify_all();
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn ANativeActivity_onCreate(activity: *mut ANativeActivity, _saved_state: *mut c_void, _saved_size: usize) {
    if activity.is_null() {
        return;
    }
    let act = &mut *activity;
    // The framework owns this table; fill in the entries in place and keep the pointer.
    if act.callbacks.is_null() {
        log("ANativeActivity callbacks table is null");
        return;
    }
    ptr::write(act.callbacks, CALLBACKS);

    let save_path = if act.internalDataPath.is_null() {
        None
    } else {
        CStr::from_ptr(act.internalDataPath)
            .to_str()
            .ok()
            .map(|s| PathBuf::from(s).join("aetheria_save.txt"))
    };
    let game = Game::new(save_path);
    crate::audio::init();
    let core = Core {
        activity,
        window: ptr::null_mut(),
        queue: ptr::null_mut(),
        egl_display: ptr::null_mut(),
        egl_surface: ptr::null_mut(),
        egl_context: ptr::null_mut(),
        renderer: None,
        game,
        width: 800,
        height: 400,
        focus: false,
        paused: false,
        has_window: false,
        egl_ready: false,
        egl_failed: false,
        quit: false,
        window_destroy_pending: false,
        exited: false,
        last_frame: Instant::now(),
        thread: None,
    };
    let shared: Shared = Arc::new((Mutex::new(core), Condvar::new()));

    // The instance pointer stays valid for the whole activity lifetime (small leak on exit).
    let handle = Box::into_raw(Box::new(shared.clone()));
    act.instance = handle as *mut c_void;

    let worker_shared = shared.clone();
    match std::thread::Builder::new().name("aetheria-game".to_string()).spawn(move || game_thread(worker_shared)) {
        Ok(join) => {
            let (lock, _) = &*shared;
            lock_core(lock).thread = Some(join);
        }
        Err(e) => {
            log(&format!("failed to start game thread: {e}"));
            return;
        }
    }

    ANativeActivity_setWindowFlags(activity, AWINDOW_FLAG_KEEP_SCREEN_ON | AWINDOW_FLAG_FULLSCREEN, 0);
    log("AETHERIA native activity started");
    // Return immediately so the Java main thread can deliver lifecycle and input callbacks.
}
