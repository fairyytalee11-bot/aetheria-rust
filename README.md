# AETHERIA - native Rust for Android

This is a native Rust remake of the AETHERIA game in `orig.html`.
It runs on Android as one native library, with `NativeActivity`, EGL and OpenGL ES 2.0.
There is no Gradle project, no Java code, no browser, no game engine and no third-party Rust crate.

## Download

- **APK (direct download):** <https://github.com/fairyytalee11-bot/aetheria-rust/releases/latest/download/Aetheria-rust.apk>
- **All releases:** <https://github.com/fairyytalee11-bot/aetheria-rust/releases>
- **Build workflow runs:** <https://github.com/fairyytalee11-bot/aetheria-rust/actions>
- **Full build steps:** [BUILDING.md](BUILDING.md)
- **Latest build artifact:** open the newest run on the Actions page and download `Aetheria-rust-apk` under **Artifacts**.

The APK is about 0.7 MB and is signed with a development key.

## Install and play

1. Download `Aetheria-rust.apk` from the link above on an Android phone (Android 8.0 or newer, arm64).
2. Allow installs from unknown sources for the browser or file manager you use.
3. Open the APK and install it. The launcher name is **AETHERIA**.
4. Pick the graphics preset and pre-render time if you want, then tap **CREATE NEW WORLD**. The title screen
   shows "BUILDING WORLD" for the pre-render time, then the world opens. To keep a run, rest at a waystone or
   use **SAVE GAME** in the pause menu.

The APK contains `arm64-v8a` for phones and `x86_64` for emulators and x86 tablets.
The build uses the development signing key in `signing/aetheria-dev.keystore` (password `aetheria`), copied to
`build/aetheria-dev.keystore`. Keep this file so new builds can install over older builds.
Make your own key before you publish the app.

## Build on GitHub (no setup on your PC)

1. Open <https://github.com/fairyytalee11-bot/aetheria-rust/actions>.
2. Select **Build Android APK**.
3. Click **Run workflow** and confirm. Every push to `main` and every published release also runs the build.
4. When the run is green, download the APK from **Artifacts** or from the Releases page.

The workflow is [`.github/workflows/android.yml`](.github/workflows/android.yml). It installs Java 17, Rust with
the Android targets, the Android command-line tools, platform 35, build-tools 35.0.0 and NDK 27.2.12479018.
Then it runs the host tests, runs `./build-android.sh`, uploads the APK artifact and attaches the APK to the release.

To build on your own Linux machine, follow every step in [BUILDING.md](BUILDING.md).

## What the game contains

- A procedural open world from the original noise, height, biome, site and landmark functions.
  Dawnrest is at the same place. Other settlements, waystones, camps and ruins are generated.
- Dawnrest village with Elder Maren, a five-kill Gloomtusk quest and a reward.
- Third-person movement, camera drag, sprint, jump, dodge, melee combo, flight and magic.
- Five elements with the HTML skill registry: 16 skills, per-skill cooldowns, hold-to-charge basic skills and
  level-8 super skills at 70 MP. Every skill has its own button: a unique emblem drawn on the pack's round
  gold frame (`tools/skill_emblems.py`), and each of the five elements has its own gem on the bottom rune row.
- Each skill has its own cast visual: charged fireballs, ice crystals, thunder bolts, stone spikes, a cyclone
  funnel, a ring of flame pillars, radial ground cracks, golden fists and sky rifts, plus matching cast poses
  and element-flavoured charge sigils (flames, orbiting stones, ice shards, arcs or gold plates).
- Title world setup: world size SMALL (radius 1400), MEDIUM (2800), BIG (5600) or INFINITE, and flying-island
  density LOW, MEDIUM or HIGH. Both options are stored in the save file.
- Title graphics preset LOW, MED or HIGH (HTML `#sQ`) sets the chunk radius, fog distance, mob cap and particle
  cap. HIGH uses the HTML values (`fogMul: 1.15`, `mobs: 90`). LOW and MED are adapted for the Rust renderer.
  The preset is stored as the extra `gfx` key in the save file.
- Deep graphics panel (title ADVANCED GRAPHICS, pause GRAPHICS): render distance, LOD distance, detail distance,
  grass distance, grass density, fog / mist, mob limit and particle percent. Every row has - and + buttons and
  applies live; the values are stored as the extra `tune` array in the save file.
- Title pre-render time (HTML `#sPre`): 5 to 90 seconds in steps of 5, default 15 s. Create and Continue show a
  "BUILDING WORLD" bar and build chunks near Dawnrest for that time before they enter the world. The value is
  stored in `world.pre`.
- HTML goblin camps: 4 to 6 goblins per camp (Goblin Scout 48 HP, Goblin Brute 150 HP, Goblin Shaman 62 HP
  with ranged bolts), 90 second respawn. Wild scouts, brutes, shamans and gloom wisps also roam the world.
- The 44 wild species from the HTML table: 20 land, 14 air and 10 water animals. Each has the HTML size, colors,
  health, speed and behavior (passive, skittish or aggressive). They spawn by height and biome around the player.
  Skittish animals flee when you come close. Aggressive animals chase and bite. You can fight them for
  experience and loot. Minnows spawn in small schools.
- Colossi from the HTML world: the Stone Titan, the Spirit Stag and the Sky Leviathan roam the world on
  fixed and generated orbits. The titan and stag shake the ground as they walk. The leviathan flies in the
  sky, far above the land. They show on the minimap while nearby.
- Loot, potions, gold, experience, levels 1-40 and ranks E-S.
- Waystones that heal and save. The game saves when you rest, use Save Game, or leave the app.
- Saves use the HTML JSON v2 format with the HTML key names (`lvl`, `xp`, `gold`, `cam`, `pitch`, `q`, `world`, `t`
  and more). The title world setup is stored in `world`. Old Rust v1 text saves still load.
- Day and night sky, fog, water, animated trees, grass and sky islands.
- A touch HUD: stats, potions, minimap, quest line, toasts, banners, pause menu, dialogue card and title screen.
- All text is drawn as geometry with a built-in stroke font. Buttons use the fantasy button pack: the round icons, menu plates and redesigned skill gems are packed into `assets/buttons/atlas.bin` and embedded in the app, so the game needs no runtime image files.

### Controls

| Action | Touch |
| --- | --- |
| Move | Left joystick |
| Look | Drag anywhere on the scene |
| Attack | Tap or hold ATTACK for a four-hit combo |
| Jump | JUMP (also rises while flying) |
| Dodge | DODGE |
| Skill | SKILL casts the selected skill. Hold it to charge Meteor, Boulder, Glacier Orb or Thunder Sphere, then release |
| Next skill | NEXT SKILL cycles the skills of the current element |
| Fly | FLY toggles flight. Look up or down and push the joystick to climb or dive |
| Sprint | SPRINT toggles fast movement |
| Element | ELEMENT cycles the five elements |
| Potion | POTION chip in the top-left panel |
| Interact | Gold prompt at the bottom center |
| Pause | Pause button at top right, or the system Back button |

## What is not included

- **Audio is best-effort.** The Rust version plays simple tones through Android AAudio for jumps, skills,
  damage, pickups, teleport and level ups. It is not the original music or sample-based sound effects, and it
  has not been verified on a real device.
- **Not a complete port yet.** `orig.html` is about 660 KB of Three.js code with many bespoke assets and scenes.
  The Rust version now uses the HTML element/skill registry, the HTML goblin camp rules, the 44 wild species,
  the roaming colossi, the HTML JSON v2 save format, the title graphics preset, the pre-render time and the
  HTML-only save fields (`elixir`, `cyc`/`auto`, `view`, `snd`, `safe`, `skx`). It also has dungeon guardians
  at ruins, the World Tree teleport to Dawnrest, terrain deformations from `def`, and enemy HP bars. The HTML
  models, animations and effects are still rendered in a simpler procedural style. The player, goblins, wisp,
  village elder and the 44 wild species now have jointed low-poly bodies with walk, swing, flap, swim and
  tail poses and a softer cloth/skin/fur shading pass with a sky rim light, but they are not the HTML meshes.
  Saves made by the HTML game
  load and round-trip the extra fields, including `def` (terrain deformations) and `skx` (skill cooldowns).
- Only touch is supported. There is no keyboard, gamepad or mouse mapping.
- The title screen has the world size, flying-island density, graphics preset, deep graphics panel and
  pre-render time. The pause menu has save, time of day, sound toggle, graphics and quit.

## How it was checked

- `cargo test --test gameplay` passes 12 host tests: world mesh validity; title, new world, joystick, jump and
  flight; dialogue, quest accept, reward, waystone rest, save file round trip, pause and quit; combat, element
  switch, skill and potion; death returning to the waypoint; charge and super skills; goblin camp crews;
  joystick left/right matching the screen direction; title world size / isles options with JSON v2 save
  round trip, legacy v1 text save load and HTML save load; title graphics preset, pre-render time, the
  pre-render wait and its save round trip;
  the wildlife registry, spawning, combat and aggression; and the colossi definitions, poses and spawning
  (some checks share one test, so the test count is 12).
- `./build-android.sh` compiles both ABIs and produces a signed APK. `apksigner verify` reports valid v2 and v3
  signatures. `zipalign -c -P 16` passes. `aapt2 dump badging` shows the expected package, label, icon,
  SDK levels, GLES 2.0 feature and both native ABIs.
- The UI layout was reviewed on the host with a CPU triangle rasterizer that draws the same `UiBatch` triangles
  as the OpenGL ES path. It is a layout check, not a device capture. The cast previews and pose previews below
  are CPU rasterizer frames too, not device captures. You can make the same preview images with the helper
  commands below.
- **Not run on a physical Android device.** The build sandbox has no KVM. A software-emulated Android 11 image
  (`-accel off`) booted far enough to start `system_server`, but the watchdog restarted it before an APK install
  could finish. So the EGL/GLES rendering, touch input, lifecycle callbacks and file saving on a real device are
  **unverified**. Please test on a phone and report what you see on the Issues page.

## Host helper commands

```bash
cargo run --bin aetheria-sim                    # short game loop smoke run
cargo test --test gameplay                      # gameplay tests
cargo run --bin ui_preview -- game out.ppm 900 420
cargo run --release --bin world_preview -- dist/p_day.ppm 0.42 29 26 1.9 0.10   # world + HUD frame
cargo run --release --bin world_preview -- models dist/models.ppm 0.42            # model showcase frames:
#   models, models_back, mobs, mobs2, mobs3, mobs4, mobs5   (optional x z after the time of day)
cargo run --release --bin world_preview -- casts dist/casts.ppm 0.42 88 88    # cast FX and pose previews:
#   casts (ground skill visuals), casts2 (cast bodies in flight), casts3 (sky rift, bolt, Doom),
#   poses (instant cast), poses2 (super cast), poses3 (Titan Charge rush)
python3 tools/skill_emblems.py                  # rebuild dist/skill_emblems_review.png
python3 tools/build_buttons_atlas.py            # rebuild assets/buttons/atlas.bin after emblem changes
python3 tools/ppm2png.py out.ppm                # make out.png without extra Python packages
```

## Project layout

| Path | Purpose |
| --- | --- |
| `src/world.rs` | Noise, terrain, biomes, sites, Dawnrest, landmarks, sky palette, chunk meshes, colliders |
| `src/game.rs` | Game state, physics, combat, AI, quest, loot, skills, wildlife, colossi, input, JSON v2 saving |
| `src/colossi.rs` | Colossus definitions, orbits and animation state |
| `src/mobs.rs` | The 44 HTML wild species and their spawn and behavior rules |
| `src/hud.rs` | Title, HUD, minimap, pause, dialogue, banners and sky drawing |
| `src/ui.rs`, `src/font.rs` | Triangle UI batch, panels, textured pack buttons, bars and the vector stroke font |
| `src/assets.rs` | Embedded button atlas decoder (tiny inflate) and sprite lookup |
| `assets/buttons/`, `tools/build_buttons_atlas.py`, `tools/skill_emblems.py` | Fantasy button pack, generated `atlas.bin`, the atlas script and the unique skill emblem drawings |
| `src/mesh.rs` | Small indexed mesh builder for low-poly world and character models |
| `src/math.rs` | Vectors, 4x4 matrices and easing helpers |
| `src/render.rs` (Android only) | OpenGL ES 2.0 renderer, shaders, chunk streaming, dynamic models |
| `src/android.rs` (Android only) | NativeActivity callbacks, EGL setup, input, game thread |
| `src/bin/sim.rs`, `src/bin/ui_preview.rs`, `src/bin/world_preview.rs` | Host smoke test, CPU UI preview and CPU world/model preview |
| `tests/gameplay.rs` | Host gameplay tests driven through the touch input path |
| `build-android.sh`, `AndroidManifest.xml`, `res/` | APK build script, manifest and vector icon |
| `.github/workflows/android.yml` | GitHub Actions build, test, artifact and release workflow |
| `BUILDING.md` | Full build steps for GitHub Actions and for a local Linux machine |

### Threading on Android

`ANativeActivity_onCreate` writes the framework's callback table and returns at once, so the Java main thread
stays responsive. The callbacks only update shared state under a mutex. A separate game thread owns the EGL
context, drains the input queue, updates the game and renders. When the window is destroyed, the callback waits
until that thread has released the surface and window. When the activity is destroyed, it waits for the thread
to exit before the library is unloaded.
