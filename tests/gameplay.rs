//! Heads-up gameplay tests that drive Game through the same touch path as Android.

use aetheria::game::{hp_max, mp_max, Game, Interact, Screen, EKind, QUEST_GOAL};
use aetheria::math::{V2, V3};
use aetheria::ui::{self, Btn};
use aetheria::world;

const W: f32 = 900.0;
const H: f32 = 420.0;

fn game() -> Game {
    let mut g = Game::new(None);
    g.resize(W, H);
    g.update(1.0 / 60.0);
    g
}

fn new_world(seed: u32) -> Game {
    let mut g = game();
    g.set_title_seed(seed);
    g.start_new_world();
    g.update(1.0 / 60.0);
    g
}

fn btn_pos(g: &Game, btn: Btn) -> (f32, f32) {
    let hits = match g.screen {
        Screen::Title => ui::title_buttons(g.w, g.h, g.has_save),
        Screen::Paused => ui::pause_buttons(g.w, g.h),
        Screen::Playing => {
            let n_sk = aetheria::game::ELEMENTS[g.player.el].skills.len();
            let mut v = ui::game_buttons(g.w, g.h, n_sk);
            v.push(ui::potion_hit(g.w, g.h));
            v.push(ui::interact_hit(g.w, g.h));
            if g.dialogue_open {
                let d = ui::dialogue_rects(g.w, g.h);
                v.extend([d.a, d.b, d.close]);
            }
            v
        }
    };
    let hit = hits
        .into_iter()
        .find(|h| h.btn == btn)
        .unwrap_or_else(|| panic!("button {:?} not on screen {:?}", btn, g.screen));
    (hit.cx(), hit.cy())
}

fn tap(g: &mut Game, btn: Btn) {
    let (x, y) = btn_pos(g, btn);
    g.pointer_down(42, x, y);
    g.update(1.0 / 60.0);
    g.pointer_up(42);
    g.update(1.0 / 60.0);
}

fn step(g: &mut Game, seconds: f32) {
    let n = (seconds * 60.0).round() as usize;
    for _ in 0..n {
        g.update(1.0 / 60.0);
    }
}

fn place_at_elder(g: &mut Game) {
    let x = g.elder.x + 1.2;
    let z = g.elder.y;
    let y = world::floor_at(x, z) + 0.05;
    g.player.pos = V3::new(x, y, z);
    g.update(1.0 / 60.0);
    assert!(matches!(g.interact, Some(Interact::Elder)), "elder prompt not found");
}

#[test]
fn world_chunk_is_valid() {
    world::set_world(3, 2200.0);
    for (cx, cz) in [(0, 0), (-1, 1), (2, -2)] {
        let m = world::build_chunk(cx, cz);
        assert!(m.verts.len() >= 60, "chunk {cx},{cz} has too few vertices ({})", m.verts.len());
        assert!(!m.idx.is_empty());
        assert!(m.verts.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
        assert!(m.verts.iter().all(|v| v.color.iter().all(|c| c.is_finite())));
        assert!(m.idx.iter().all(|&i| (i as usize) < m.verts.len()));
    }
}

#[test]
fn title_starts_world_and_controls_move_jump_fly() {
    let mut g = game();
    assert_eq!(g.screen, Screen::Title);
    let site = world::site_by_name("Dawnrest").expect("Dawnrest exists");
    assert!((site.x - 30.0).abs() < 0.01 && (site.z - 10.0).abs() < 0.01, "wrong Dawnrest chosen: {site:?}");

    tap(&mut g, Btn::Create);
    assert_eq!(g.screen, Screen::Title, "pre-render keeps the title screen");
    assert!(g.prerender.is_some(), "pre-render wait did not start");
    step(&mut g, 16.0);
    assert_eq!(g.screen, Screen::Playing);
    let spawn = g.player.pos;
    assert!((spawn.x - g.spawn.x).abs() < 0.5 && (spawn.z - g.spawn.z).abs() < 0.5);

    // Joystick: drag up from the joystick centre and walk for two seconds.
    let s = ui::ui_scale(W, H);
    let (jx, jy) = ui::joy_center(W, H, s);
    g.pointer_down(7, jx, jy);
    g.pointer_move(7, jx, jy - 45.0);
    step(&mut g, 2.0);
    g.pointer_up(7);
    step(&mut g, 0.2);
    let moved = ((g.player.pos.x - spawn.x).powi(2) + (g.player.pos.z - spawn.z).powi(2)).sqrt();
    assert!(moved > 3.0, "joystick did not move the player (moved {moved:.2} m)");

    // Jump.
    let floor0 = world::floor_at(g.player.pos.x, g.player.pos.z);
    tap(&mut g, Btn::Jump);
    let mut peak = g.player.pos.y;
    for _ in 0..30 {
        g.update(1.0 / 60.0);
        peak = peak.max(g.player.pos.y);
    }
    assert!(peak > floor0 + 0.3, "jump did not lift the player (peak {peak:.2}, floor {floor0:.2})");
    step(&mut g, 1.0);
    assert!(g.player.on_ground, "player did not land after jumping");

    // Fly on, rise, then fly off and land.
    let ground_before = world::floor_at(g.player.pos.x, g.player.pos.z);
    tap(&mut g, Btn::Fly);
    assert!(g.player.fly);
    // Look up, then push the joystick forward to climb.
    g.cam_pitch = -0.8;
    let (jx, jy) = ui::joy_center(W, H, s);
    g.pointer_down(8, jx, jy);
    g.pointer_move(8, jx, jy - 45.0);
    step(&mut g, 0.8);
    g.pointer_up(8);
    assert!(g.player.pos.y > ground_before + 1.5, "flight did not gain height ({:.2} vs {:.2})", g.player.pos.y, ground_before);
    tap(&mut g, Btn::Fly);
    assert!(!g.player.fly);
    step(&mut g, 4.0);
    assert!(g.player.on_ground, "player did not land after flight");
}

#[test]
fn quest_dialogue_reward_rest_save_load_and_pause() {
    let path = std::env::temp_dir().join(format!("aetheria_test_{}.save", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut g = Game::new(Some(path.clone()));
    g.resize(W, H);
    g.update(1.0 / 60.0);
    g.set_title_seed(7);
    g.start_new_world();
    g.update(1.0 / 60.0);
    assert_eq!(g.player.gold, 0);

    // Talk: accept the quest, close the card.
    place_at_elder(&mut g);
    tap(&mut g, Btn::Interact);
    assert!(g.dialogue_open);
    assert_eq!(g.dialogue_button_labels().0, "ACCEPT QUEST");
    tap(&mut g, Btn::DialogueA);
    assert_eq!(g.quest, 1);
    assert_eq!(g.quest_kills, 0);
    tap(&mut g, Btn::DialogueB);
    assert!(!g.dialogue_open);

    // Finish the quest, return, claim the reward.
    g.quest_kills = QUEST_GOAL;
    g.quest = 2;
    g.update(1.0 / 60.0);
    place_at_elder(&mut g);
    tap(&mut g, Btn::Interact);
    assert_eq!(g.dialogue_button_labels().0, "CLAIM REWARD");
    let (gold0, pots0) = (g.player.gold, g.player.pots);
    tap(&mut g, Btn::DialogueA);
    assert_eq!(g.quest, 3);
    assert_eq!(g.player.gold, gold0 + 120);
    assert_eq!(g.player.pots, pots0 + 2);
    tap(&mut g, Btn::DialogueB);
    assert!(!g.dialogue_open);

    // Waystone rest restores health and mana, and writes the save.
    g.player.hp = 5.0;
    g.player.mp = 1.0;
    g.player.pos = V3::new(g.dawn_site.pad_x, world::floor_at(g.dawn_site.pad_x, g.dawn_site.pad_z) + 0.05, g.dawn_site.pad_z);
    g.update(1.0 / 60.0);
    assert!(matches!(g.interact, Some(Interact::Rest(_))), "waystone prompt missing");
    tap(&mut g, Btn::Interact);
    assert_eq!(g.player.hp, hp_max(g.player.lvl));
    assert_eq!(g.player.mp, mp_max(g.player.lvl));
    assert!(path.exists(), "rest did not save");
    let saved_gold = g.player.gold;

    // Pause and resume through the Android back button and the Resume button.
    assert!(!g.on_back(), "back should be consumed by the pause screen");
    assert_eq!(g.screen, Screen::Paused);
    tap(&mut g, Btn::Resume);
    assert_eq!(g.screen, Screen::Playing);
    g.player.gold += 7;
    g.save_now(false);
    let expect_gold = g.player.gold;

    // A fresh process (new Game) sees Continue and restores the run.
    let mut g2 = Game::new(Some(path.clone()));
    g2.resize(W, H);
    g2.update(1.0 / 60.0);
    assert!(g2.has_save);
    assert!(ui::title_buttons(W, H, g2.has_save).iter().any(|h| h.btn == Btn::Continue));
    tap(&mut g2, Btn::Continue);
    step(&mut g2, 16.0);
    assert_eq!(g2.screen, Screen::Playing);
    assert_eq!(g2.seed_input, 7);
    assert_eq!(g2.player.gold, expect_gold.max(saved_gold));
    assert_eq!(g2.quest, 3);
    assert!(g2.save_string().contains("\"v\":2"), "save is not JSON v2");

    // OS backgrounding during play auto-pauses; back from title asks to quit.
    g2.on_os_pause();
    assert_eq!(g2.screen, Screen::Paused);
    g2.on_back();
    assert_eq!(g2.screen, Screen::Playing);
    g2.on_back();
    tap(&mut g2, Btn::Quit);
    assert_eq!(g2.screen, Screen::Title);
    // Back on the title returns true, which tells the Android glue to finish the activity.
    assert!(g2.on_back());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn combat_element_skill_and_potion() {
    let mut g = new_world(3);
    g.player.lvl = 10;
    g.player.hp = hp_max(10);
    g.player.mp = mp_max(10);
    g.player.pots = 2;

    // Let the open world spawn enemies around Dawnrest, then bring one close.
    step(&mut g, 6.0);
    assert!(!g.enemies.is_empty(), "no enemies spawned in six seconds");
    let idx = g
        .enemies
        .iter()
        .position(|e| e.alive && e.kind != EKind::Wisp)
        .or_else(|| g.enemies.iter().position(|e| e.alive))
        .expect("an alive enemy");
    let (ex, ez) = (g.enemies[idx].pos.x, g.enemies[idx].pos.z);
    let floor = world::floor_at(ex, ez);
    {
        let e = &mut g.enemies[idx];
        e.pos = V3::new(ex, floor + 0.9, ez);
        e.hp = 8.0;
        e.max_hp = 8.0;
        e.dmg = 0.0;
        e.speed = 0.0;
        e.attack_range = 0.0;
        e.atk_cd = 99.0;
    }
    g.quest = 1;
    g.quest_kills = 0;
    g.player.pos = V3::new(ex - 2.0, world::floor_at(ex - 2.0, ez) + 0.05, ez);
    g.player.yaw = -std::f32::consts::FRAC_PI_2;
    g.cam_yaw = g.player.yaw;
    step(&mut g, 0.1);

    let (ax, ay) = btn_pos(&g, Btn::Attack);
    g.pointer_down(1, ax, ay);
    step(&mut g, 2.2);
    g.pointer_up(1);
    assert_eq!(g.player.kills, 1, "attack did not kill the enemy");
    assert!(!g.enemies[idx].alive);
    assert_eq!(g.quest_kills, 1, "quest kill was not counted");
    assert!(g.player.xp > 0, "kill gave no experience");

    // Element gems: tapping another element gem switches element.
    let el0 = g.player.el;
    tap(&mut g, Btn::ElemAt(((el0 + 1) % 5) as u8));
    assert_ne!(g.player.el, el0);
    // Skill gem spends mana and starts a cooldown.
    g.player.mp = mp_max(10);
    tap(&mut g, Btn::SkillAt(0));
    assert!(g.player.mp < mp_max(10), "skill did not spend mana");
    assert!(g.player.skill_cd > 0.0);

    // Potion heals and uses one charge.
    g.player.hp = 10.0;
    let pots0 = g.player.pots;
    tap(&mut g, Btn::Potion);
    assert!(g.player.hp > 10.0, "potion did not heal");
    assert_eq!(g.player.pots, pots0 - 1);
}

#[test]
fn death_returns_to_waypoint() {
    let mut g = new_world(3);
    g.player.lvl = 3;
    g.player.hp = 1.0;
    g.player.dead_t = 0.05;
    let spawn = g.spawn;
    step(&mut g, 0.5);
    assert!(g.player.dead_t <= 0.0);
    assert_eq!(g.player.hp, hp_max(3));
    let d = ((g.player.pos.x - spawn.x).powi(2) + (g.player.pos.z - spawn.z).powi(2)).sqrt();
    assert!(d < 3.0, "respawn not at waypoint (distance {d:.2})");
}

#[test]
fn html_skills_charge_and_super() {
    let mut g = new_world(3);
    g.player.lvl = 10;
    g.player.mp = mp_max(10);
    // Fire / Inferno Meteor: hold to charge, release to spend mana and start cooldown.
    let (x, y) = btn_pos(&g, Btn::SkillAt(0));
    g.pointer_down(7, x, y);
    step(&mut g, 0.9);
    assert!(g.player.mp > mp_max(10) - 2.0, "mana must be spent on release");
    g.pointer_up(7);
    step(&mut g, 0.5);
    assert!(g.player.mp < mp_max(10) - 10.0, "charged meteor should cost more than 8 MP");
    assert!(g.player.sk_cd[0] > 0.0, "meteor cooldown did not start");
    // Pick the third fire skill gem: Meteor Apocalypse (super, 70 MP, level 8).
    g.player.mp = mp_max(10);
    let before = g.player.mp;
    tap(&mut g, Btn::SkillAt(2));
    assert!((before - g.player.mp - 70.0).abs() < 0.6, "super should cost 70 MP, spent {}", before - g.player.mp);
    assert!(g.player.sk_cd[2] > 0.0, "super cooldown did not start");
    assert!(!g.booms.is_empty(), "super queued no explosions");
    step(&mut g, 2.5);
    assert!(g.booms.is_empty(), "queued explosions did not resolve");
}

#[test]
fn goblin_camps_spawn_scout_brute_and_shaman() {
    let mut g = new_world(3);
    let camp = world::site_by_name("Gloomtusk Camp").expect("camp site");
    let x = camp.pad_x + 6.0;
    let z = camp.pad_z;
    g.player.pos = V3::new(x, world::floor_at(x, z) + 0.05, z);
    g.update(1.0 / 60.0);
    let key = ((camp.x.round() as i32) * 2 + 1, (camp.z.round() as i32) * 2 + 1);
    let crew: Vec<_> = g.enemies.iter().filter(|e| e.key == key && e.alive).collect();
    assert!((4..=6).contains(&crew.len()), "camp crew size {}", crew.len());
    assert!(crew.iter().any(|e| e.kind == EKind::Brute), "no brute");
    assert!(crew.iter().any(|e| e.kind == EKind::Shaman), "no shaman");
    assert!(crew.iter().any(|e| e.kind == EKind::Raider), "no scout");
    assert!((crew.iter().find(|e| e.kind == EKind::Brute).unwrap().max_hp - 150.0).abs() < 0.1);
    assert!((crew.iter().find(|e| e.kind == EKind::Shaman).unwrap().max_hp - 62.0).abs() < 0.1);
    assert!((crew.iter().find(|e| e.kind == EKind::Raider).unwrap().max_hp - 48.0).abs() < 0.1);
}

#[test]
fn joystick_right_moves_toward_screen_right() {
    let mut g = new_world(3);
    // Use a non-zero camera yaw so the test covers the rotated basis too.
    g.cam_yaw = 0.7;
    step(&mut g, 0.05);
    let p0 = g.player.pos;
    g.joy = V2::new(1.0, 0.0);
    step(&mut g, 0.5);
    let d = g.player.pos - p0;
    let right = V2::new(-g.cam_yaw.cos(), g.cam_yaw.sin());
    let dot = d.x * right.x + d.z * right.y;
    assert!(dot > 0.5, "joystick right moved left: dot={dot}");

    g.joy = V2::new(-1.0, 0.0);
    let p1 = g.player.pos;
    step(&mut g, 0.5);
    let d2 = g.player.pos - p1;
    let dot2 = d2.x * right.x + d2.z * right.y;
    assert!(dot2 < -0.5, "joystick left moved right: dot={dot2}");
}

#[test]
fn title_world_size_and_isles_cycle_and_save() {
    let mut g = game();
    assert_eq!(g.world_size, 3, "default world is infinite");
    assert_eq!(g.isles, 1, "default isles are medium");
    tap(&mut g, Btn::WorldSize);
    assert_eq!(g.world_size, 0, "size did not cycle to small");
    assert!((world::world_r() - 1400.0).abs() < 0.5, "small world radius not set");
    tap(&mut g, Btn::Isles);
    assert_eq!(g.isles, 2, "isles did not cycle to high");
    assert!((world::isles_density() - 0.86).abs() < 0.01, "high isle density not set");
    g.start_new_world();
    let raw = g.save_string();
    assert!(raw.trim_start().starts_with('{'), "save is not JSON");
    assert!(raw.contains("\"size\":\"small\"") && raw.contains("\"isles\":\"high\""), "world setup missing: {raw}");
    let d = aetheria::game::parse_save(&raw).expect("new save should parse");
    assert_eq!(d.world_size, 0);
    assert_eq!(d.isles, 2);
    assert_eq!(d.seed, g.seed_input);
    // Legacy v1 text saves from 1.0.4 to 1.0.6 still load.
    let v1 = "v=1\nseed=4\nsize=0\nisles=2\nlvl=3\nxp=10\ngold=20\npots=1\nkills=2\ndeaths=0\nhp=120\nmp=70\nel=1\nskill=0\nx=1\nz=2\nyaw=0\ncam_yaw=0\ncam_pitch=0.3\ntod=0.5\nquest=0\nqkills=0\n";
    let od = aetheria::game::parse_save(v1).expect("legacy v1 save should parse");
    assert_eq!(od.seed, 4);
    assert_eq!(od.world_size, 0);
    assert_eq!(od.isles, 2);
    assert_eq!(od.lvl, 3);
    // Old v1 saves with no world options must load as infinite / medium.
    let old: String = v1
        .lines()
        .filter(|l| !l.starts_with("size=") && !l.starts_with("isles="))
        .collect::<Vec<_>>()
        .join("\n");
    let od = aetheria::game::parse_save(&old).expect("old save should parse");
    assert_eq!(od.world_size, 3);
    assert_eq!(od.isles, 1);
    // An HTML v2 save file with extra HTML fields loads.
    let html = "{\"v\":2,\"lvl\":5,\"xp\":77,\"gold\":9,\"pots\":3,\"kills\":4,\"deaths\":1,\"hp\":130,\"mp\":64,\"elixir\":2,\"cyc\":false,\"skx\":{},\"skill\":1,\"el\":2,\"x\":-12.5,\"y\":9,\"z\":33.25,\"fly\":true,\"yaw\":1.2,\"cam\":0.5,\"pitch\":0.3,\"view\":1,\"tod\":0.25,\"auto\":true,\"q\":1,\"snd\":false,\"safe\":{\"x\":1,\"z\":2},\"world\":{\"seed\":\"7\",\"seedNum\":7,\"size\":\"big\",\"isles\":\"low\",\"pre\":30},\"def\":[],\"t\":123}";
    let hd = aetheria::game::parse_save(html).expect("HTML v2 save should parse");
    assert_eq!(hd.seed, 7);
    assert_eq!(hd.world_size, 2);
    assert_eq!(hd.isles, 0);
    assert_eq!(hd.lvl, 5);
    assert_eq!(hd.el, 2);
    assert_eq!(hd.skill, 1);
    assert_eq!(hd.quest, 1);
    assert_eq!(hd.pre_secs, 30, "HTML world.pre is kept");
    assert_eq!(hd.quality, 1, "an HTML save with no gfx key uses MED");
    assert!((hd.x + 12.5).abs() < 0.01 && (hd.z - 33.25).abs() < 0.01);
    // Broken or wrong-version JSON is rejected.
    assert!(aetheria::game::parse_save("{\"v\":1,\"lvl\":2}").is_none());
    assert!(aetheria::game::parse_save("{\"v\":2").is_none());
    assert!(aetheria::game::parse_save("{\"v\":2,\"lvl\":99}").is_none());
}

#[test]
fn title_graphics_preset_and_prerender() {
    let mut g = game();
    assert_eq!(g.quality, 1, "default graphics preset is MED");
    assert_eq!(g.pre_secs, 15, "default pre-render time is 15 s");
    assert!((g.fog_mul() - 1.0).abs() < 1e-6);
    assert_eq!((g.chunk_radius(), g.mob_cap(), g.particle_cap()), (4, 70, 340));

    tap(&mut g, Btn::QualityLow);
    assert_eq!(g.quality, 0);
    assert!((g.fog_mul() - 0.85).abs() < 1e-6);
    assert_eq!((g.chunk_radius(), g.mob_cap(), g.particle_cap()), (3, 45, 260));
    tap(&mut g, Btn::QualityHigh);
    assert_eq!(g.quality, 2);
    assert!((g.fog_mul() - 1.15).abs() < 1e-6, "HIGH fog scale must match the HTML 1.15");
    assert_eq!((g.chunk_radius(), g.mob_cap(), g.particle_cap()), (5, 90, 420));

    // Pre-render time steps by 5 s in 5..=90 and wraps at both ends.
    tap(&mut g, Btn::PreNext);
    assert_eq!(g.pre_secs, 20);
    tap(&mut g, Btn::PrePrev);
    assert_eq!(g.pre_secs, 15);
    for _ in 0..2 {
        tap(&mut g, Btn::PrePrev);
    }
    assert_eq!(g.pre_secs, 5, "pre-render time cannot go below 5 s");
    tap(&mut g, Btn::PrePrev);
    assert_eq!(g.pre_secs, 90, "pre-render time wraps to 90 s");
    tap(&mut g, Btn::PreNext);
    assert_eq!(g.pre_secs, 5);
    tap(&mut g, Btn::PreNext);
    assert_eq!(g.pre_secs, 10);

    // The preset and the pre-render time survive a save round trip.
    g.start_new_world();
    let raw = g.save_string();
    assert!(raw.contains("\"pre\":10") && raw.contains("\"gfx\":\"high\""), "settings missing: {raw}");
    let d = aetheria::game::parse_save(&raw).expect("save should parse");
    assert_eq!(d.pre_secs, 10);
    assert_eq!(d.quality, 2);

    // Create waits for the pre-render time, then enters the world.
    let mut g2 = game();
    tap(&mut g2, Btn::Create);
    step(&mut g2, 14.5);
    assert_eq!(g2.screen, Screen::Title, "entered before the 15 s pre-render time");
    step(&mut g2, 1.0);
    assert_eq!(g2.screen, Screen::Playing);
    assert!(g2.prerender.is_none());

    // Title buttons are blocked during the wait.
    let mut g3 = game();
    tap(&mut g3, Btn::Create);
    step(&mut g3, 5.0);
    tap(&mut g3, Btn::SeedNext);
    assert_eq!(g3.seed_input, 0, "title buttons must be blocked during pre-render");
    step(&mut g3, 10.5);
    assert_eq!(g3.screen, Screen::Playing);
}

#[test]
fn wildlife_species_registry_spawn_and_combat() {
    use aetheria::mobs;
    assert_eq!(mobs::SPECIES_N, 44, "the HTML table has 44 species");
    let count = |d: u8| mobs::SPECIES.iter().filter(|s| s.dom == d).count();
    assert_eq!(count(mobs::LAND), 20);
    assert_eq!(count(mobs::AIR), 14);
    assert_eq!(count(mobs::WATER), 10);
    // A few rows match the HTML stats exactly.
    let wolf = mobs::SPECIES.iter().find(|s| s.name == "Gray Wolf").unwrap();
    assert_eq!((wolf.hp, wolf.size, wolf.beh), (48.0, 1.05, mobs::AGGRO));
    assert_eq!((wolf.c1[0] * 255.0).round() as i32, 0x7A);
    let whale = mobs::SPECIES.iter().find(|s| s.name == "Cloud Whale").unwrap();
    assert_eq!((whale.hp, whale.dom, whale.size), (500.0, mobs::AIR, 7.0));
    let minnow = mobs::SPECIES.iter().find(|s| s.name == "Silver Minnow").unwrap();
    assert!(minnow.school && minnow.dom == mobs::WATER);

    // Spawning: after a few seconds wildlife appears around the player.
    let mut g = new_world(3);
    step(&mut g, 10.0);
    assert!(!g.mobs.is_empty(), "no wildlife spawned");
    assert!(g.mobs.iter().any(|m| m.alive), "no alive wildlife");

    // Combat: put a Meadow Hare right in front of the player and kill it.
    g.mobs.clear();
    let (px, pz) = (g.player.pos.x, g.player.pos.z);
    let hx = px + 2.0;
    let mut zero = || 0.5f32;
    let mut hare = mobs::spawn(0, hx, pz, world::floor_at(hx, pz), &mut zero);
    hare.stun = 99.0; // hold it still for the test
    g.mobs.push(hare);
    g.player.pos = V3::new(px, world::floor_at(px, pz) + 0.05, pz);
    g.player.yaw = std::f32::consts::FRAC_PI_2; // face +X
    g.cam_yaw = g.player.yaw;
    let (xp0, lvl0, k0) = (g.player.xp, g.player.lvl, g.player.kills);
    let (ax, ay) = btn_pos(&g, Btn::Attack);
    g.pointer_down(1, ax, ay);
    for _ in 0..96 {
        g.update(1.0 / 60.0);
        // Keep only the hare, so newly spawned wildlife cannot take the hit. Filter by position:
        // new spawns can be inserted at the front of the list, not only appended.
        g.mobs.retain(|m| (m.pos.x - hx).hypot(m.pos.z - pz) < 2.0);
    }
    g.pointer_up(1);
    assert_eq!(g.player.kills, k0 + 1, "attack did not kill the hare");
    // A killed mob is removed from the list after its death timer, so accept an empty list too.
    assert!(g.mobs.is_empty() || !g.mobs[0].alive, "hare should be dead");
    assert!(g.player.xp > xp0 || g.player.lvl > lvl0, "mob kill gave no experience");

    // Aggro: a Gray Wolf chases and bites the player.
    g.mobs.clear();
    g.player.hp = hp_max(g.player.lvl);
    g.player.invuln = 0.0;
    g.player.dead_t = 0.0;
    let mut wolf_m = mobs::spawn(4, px + 2.5, pz, world::floor_at(px + 2.5, pz), &mut zero);
    wolf_m.yaw = -std::f32::consts::FRAC_PI_2;
    g.mobs.push(wolf_m);
    step(&mut g, 2.0);
    let hp_max_now = hp_max(g.player.lvl);
    assert!(g.mobs[0].st == mobs::ST_CHASE || !g.mobs[0].alive, "wolf did not chase the player");
    assert!(g.player.hp < hp_max_now, "wolf did not bite the player (hp {} of {})", g.player.hp, hp_max_now);
}

#[test]
fn colossi_definitions_pose_and_spawn() {
    use aetheria::colossi;
    // Colossus hashes use the world seed, so set the world first.
    let mut g = new_world(3);
    // The three fixed colossi match the HTML COLOSSI_DEF.
    let defs = colossi::defs_near(0.0, 0.0);
    let titan = defs.iter().find(|d| d.typ == colossi::TITAN).unwrap().clone();
    let stag = defs.iter().find(|d| d.typ == colossi::STAG).unwrap().clone();
    let levi = defs.iter().find(|d| d.typ == colossi::LEVI).unwrap().clone();
    assert_eq!((titan.ax, titan.az, titan.r, titan.spd), (380.0, -430.0, 150.0, 2.4));
    assert_eq!((stag.ax, stag.az, stag.r, stag.spd), (-260.0, 380.0, 90.0, 3.2));
    assert_eq!((levi.ax, levi.az, levi.r, levi.spd, levi.alt), (260.0, -980.0, 650.0, 34.0, 300.0));
    assert_eq!(titan.name(), "Stone Titan");
    assert_eq!(stag.name(), "Spirit Stag");
    assert_eq!(levi.name(), "Sky Leviathan");
    // Random cell colossi exist and stay in the HTML stat ranges.
    let mut random = 0;
    for a in -4..=4 {
        for b in -4..=4 {
            let cx = a as f32 * colossi::CCELL + 100.0;
            let cz = b as f32 * colossi::CCELL + 100.0;
            for d in colossi::defs_near(cx, cz) {
                if d.key > 3 {
                    random += 1;
                    assert!(d.r > 80.0 && d.spd >= 3.0);
                    if d.is_levi() {
                        assert!(d.alt >= 260.0 && d.alt <= 410.0);
                    }
                }
            }
        }
    }
    assert!(random > 0, "no random cell colossi found");
    // Pose follows the orbit: the titan stays R away from its axis and on the ground.
    let p = colossi::pose(&titan, 0.0);
    let dist = ((p.x - titan.ax).powi(2) + (p.z - titan.az).powi(2)).sqrt();
    assert!((dist - titan.r).abs() < 0.01, "titan orbit radius {dist}");
    assert!((p.y - world::height_at(p.x, p.z)).abs() < 0.01);

    // Spawning: stand next to the titan's current position; it appears and walks.
    let now = g.time;
    let p0 = colossi::pose(&titan, now + colossi::t0_of(&titan));
    let x = p0.x + 30.0;
    let z = p0.z;
    g.player.pos = V3::new(x, world::floor_at(x, z) + 0.05, z);
    g.update(1.0 / 60.0);
    let c = g.colossi.iter().find(|c| c.def.typ == colossi::TITAN).expect("titan did not spawn").clone();
    assert!(c.dist < 80.0, "titan spawned too far: {}", c.dist);
    let (x0, z0) = (c.pos.x, c.pos.z);
    step(&mut g, 2.0);
    let c = g.colossi.iter().find(|c| c.def.typ == colossi::TITAN).expect("titan vanished");
    assert!(c.phase > 0.1, "titan did not animate");
    assert!((c.pos.x - x0).hypot(c.pos.z - z0) > 0.2, "titan did not move");
}
