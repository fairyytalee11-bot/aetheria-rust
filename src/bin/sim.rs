//! Small command-line harness used to test the game without Android.

use aetheria::game::Game;

fn main() {
    let mut g = Game::new(None);
    g.resize(900.0, 420.0);
    g.update(0.016);
    println!("screen: title, seed {}", g.seed_input);
    g.set_title_seed(3);
    g.start_new_world();
    println!(
        "spawn at ({:.1},{:.1},{:.1}), Dawnrest at ({:.0},{:.0})",
        g.player.pos.x, g.player.pos.y, g.player.pos.z, g.dawn_site.x, g.dawn_site.z
    );
    g.update(0.016);
    println!("player at ({:.1},{:.1},{:.1}), level {}", g.player.pos.x, g.player.pos.y, g.player.pos.z, g.player.lvl);
    // Walk forward by holding the joystick up through a touch on the joystick base.
    g.pointer_down(7, 70.0, 350.0);
    g.pointer_move(7, 70.0, 330.0);
    for _ in 0..180 {
        g.update(1.0 / 60.0);
    }
    g.pointer_up(7);
    println!("walked to ({:.1},{:.1},{:.1})", g.player.pos.x, g.player.pos.y, g.player.pos.z);
    // Exercise an attack.
    g.pointer_down(1, 850.0, 360.0);
    for _ in 0..40 {
        g.update(1.0 / 60.0);
    }
    g.pointer_up(1);
    println!("after attack: combo {}, kills {}", g.player.combo, g.player.kills);
    let save = g.save_string();
    let parsed = aetheria::game::parse_save(&save);
    println!("save parses: {}", parsed.is_some());
}
