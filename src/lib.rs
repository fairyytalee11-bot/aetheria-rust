//! AETHERIA - native Rust conversion of the open-world action game.

pub mod assets;
pub mod colossi;
pub mod font;
pub mod audio;
pub mod game;
pub mod hud;
pub mod math;
pub mod mesh;
pub mod mobs;
pub mod ui;
pub mod world;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(not(target_os = "android"))]
pub mod android {
    pub fn log(_msg: &str) {}
}
pub mod render;
