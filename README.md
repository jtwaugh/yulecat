# Yule Cat

A browser game inspired by Jólakötturinn, the Icelandic Yule Cat. You play a huge, fluffy black cat racing across Snæfellsnes in 1900, scaring children who have no new clothes for Christmas before the sun comes up.

- [MVP design doc](https://claude.ai/artifact/9RzaT8EkcpcbwAtaxyLMdv)


## Status

Milestone 6, the release: a loading bar, a settings panel, a message and a trailer for browsers that can't play, and the map credits. It has not been published anywhere.

| Target | Measured on 22 December 2026 |
|---|---|
| Under 60 MB compressed before play | About 7 MB with gzip, 5 MB with Brotli |
| Under 15 seconds to control at 50 Mbps | 2.2 s, from a local server held to 50 Mbps, on an M1 Pro |
| 60 fps at 1080p on an integrated-GPU laptop | Not tested on such a laptop |

Milestone 5 made the full loop: twelve children in six villages (Ólafsvík 4, Sandur 2, Arnarstapi 2, Hellnar 1, Búðir 1, Grundarfjörður 2), one night. It starts at midnight on 24 December 1900 on the glacier and ends when the sun clears the horizon at 10:09, which takes twelve minutes. The sky is the clock. Scare all twelve, or run out of night, and a Christmas morning card gives the children scared, the time to spare, your grace and your score, shows your grace under the goal, keeps your best score in the browser, and offers another night. Each child scared is worth 1000 points plus twice your grace, and, once all twelve are done, each game minute to spare is worth 5.

The list is grouped by village, with an arrow and distance to each from where the cat faces. Far off, each unpaid home shows as an orange light. At a window it is put away, so that nothing covers the room.

Grace starts at 100. A child who cries costs 12, a swinging tail that knocks a milk pail 4, and setting the church bell humming or roaring at a window 6 each. Nothing breaks, and there is no game over. A fright given before sunrise still counts if the sock goes up after it.

The night gets harder as the list gets shorter. A child stares back for 2.6 seconds while fewer than two are scared, 2 seconds from two, 1.4 from five and 1 from nine, and the glances come further apart. Each house still to come puts out one more milk pail at each of those steps, from one up to four. From five on, a hiss at a child who isn't looking counts for less, so a meow and a hiss no longer do it blind.

The wind rises to a howl with speed and nearly drops out at a creep, the cat purrs as it nears a child and its paws thump, and the night music adds a layer at each dawn warning. Sound starts with your first key or click.

The milestone's test has not been run: a first-time player should scare about half the list, and a practised one should be able to get all twelve.

## Run it

You need Rust with the `wasm32-unknown-unknown` target, [Trunk](https://trunkrs.dev), and Python 3.

```bash
trunk build --release
```

```bash
python3 tools/bench_server.py
```

Then open <http://localhost:8018/> in Chrome, Edge, or Safari 26 or later. `dist/` is a plain static site.

The splash screen offers two kinds of night. **One evening** is the timed night: twelve minutes from midnight to sunrise, with a score and a best score. **Free play** stops the clock at midnight and keeps no score; it ends only when all twelve are scared. The Menu button in the pause panel or on the morning card returns to it, and choosing again starts a new night.

WASD or the arrow keys walk and turn, Shift sprints, C creeps. Walking goes at 20 mph, fast enough for the tail to knock a pail over or set the church bell humming; creeping is half that and quiet. Standing still, hold Space to coil and let go to pounce: the longer the hold, up to about a second, the longer the leap. Running, Space jumps at once. At a sprint the speed comes from the hind legs, a shove with each bound and a glide until the next, and climbing is slower than the flat. S or the down arrow stops the cat and sits it down. Run at water to see what it thinks of that. Also, dragging looks around and scrolling zooms.

On a gamepad, the left stick walks and turns, the right stick looks around, the right trigger sprints, the left trigger or B creeps, and A jumps or pounces. Y roars. At the window, either stick moves the eye, A hisses, X taps, Y roars, and pulling the left stick back slinks away.

The village to make for is marked in gold on the picture, or at its edge when it is out of view, and stays the same until everyone listed there is scared. Every kilometre or so of open country something turns up on the way. Jump the fish racks (1 grace back, 20 points), weave through the five cairns without touching one (2 grace, 40 points), or run down a Yule Lad on his sled, which is easier with a pounce at the end (4 grace, 80 points). Each also gives five seconds of extra speed. Hitting a rack or a cairn costs 2 grace and more than half your speed. Going round them costs nothing.

R roars. Out in the open the roar rolls over the valley, shakes the snow off the roofs, wakes the neighbours and lights the windows of listed children within 400 m, while the other children hide. The clock starts with your first move. The cat starts on the glacier, facing Ólafsvík. Creep or walk up to it to look in.

At the window, the mouse or A and D move the eye, Space or a click hisses, E taps the glass, R roars, and S slinks away. A hiss frightens a child who is looking at you; one who isn't needs two. A tap makes them look. A roar frightens at once, but it costs 6 grace and the other two hide for 20 seconds. Once the name is crossed off, go about 45 m away and new children move in.

You cannot hit a house. At a sprint the cat leaps what is in its way, it skids down to a walk for a village, and it slides along any wall it meets slowly. Along the top of the picture is what to do now, how many are scared and how far the night has gone; along the foot, the buttons that work where you are, for the keyboard or for a gamepad, whichever you used last. At a window only one line and the buttons stay, in a corner, and during a scare they go too. Pause, at the top right (Esc, P or Start on a gamepad), pauses the night. It has sound and volume, picture quality, camera shake, motion blur, a clock in figures, speed and frame rate, full screen, the keys and the credits. Shake and blur start off if your system asks for reduced motion. Quality starts on Automatic, which steps down if the frame rate stays under 48 and does not step back up.

Run the tests with `cargo test --workspace`. While working, `trunk build --cargo-profile quick` builds in a few seconds; use `--release` to measure frame rates.

## Frame rate

<http://localhost:8018/?bench> plays a fixed 32-second run and adds the result to `bench/results.jsonl`. Keep the window in front: browsers slow down pages that are hidden.

The last run, on 22 December 2026 in the Claude app's browser (Chrome 156, 1920×1080), gave 78 fps with fur filling the screen, 79 creeping, 96 trotting and 118 sprinting, with the worst frame at 43 ms. The Mac was busy with other work, so repeat it on a quiet one. The benchmark predates milestone 5 and does not visit a village; the room at the window ran at about 120 fps.

The table is older, from before the present coat, face, houses and window. On an M1 Pro MacBook Pro, 21 December 2026, on mains power:

| | Chrome 159, 1897×1080, 120 Hz | Safari 27.2, 1755×1080, 60 Hz |
|---|---|---|
| Fur filling the screen | 111 fps, worst frame 14 ms | 60 fps, worst frame 20 ms |
| Creep | 120 fps, worst 14 ms | 60 fps, worst 21 ms |
| Trot | 120 fps, worst 10 ms | 60 fps, worst 20 ms |
| Sprint, 500 mph | 120 fps, worst 10 ms | 60 fps, worst 51 ms (2 late frames of 718) |

An M1 Pro is faster than many laptops with integrated graphics, so a weaker one still needs testing. Fur close up is the tightest case. `?shells=16` halves its layers, to try on a slower machine.

The download is about 7 MB compressed, map included.

Headless Chrome 159 at 1920×1080 on the same M1 Pro, which caps it at 60 fps, held 57 to 60 fps with the machine fairly quiet and fell to 35 to 50 when other work was running. The build from before milestone 6 did the same, so repeat any measurement on a quiet Mac.

`python3 tools/bench_server.py 8018 50` sends the game's code at 50 Mbps, to time a slow load. `?bench` records it as `loaded`, in milliseconds.

## Hosting

Upload `dist/` to any static host. It must use HTTPS (browsers only allow WebGPU on secure pages), send `.wasm` as `application/wasm`, and should compress it with Brotli or gzip.

## Browsers

The game needs WebGPU: a current desktop Chrome or Edge, Safari 26 or later, or Firefox on Windows or a Mac ([support table](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status)). Linux support is patchy. There are no touch controls. Milestone 6 has been tried only in Chrome.

`web/trailer.mp4` and `web/trailer.jpg`, shown to browsers that can't play, are a silent 15-second recording of the game. Record them again after a large change in how it looks.

## Looking at things

Add these to the address: `auto=creep`, `trot`, `sprint` or `still` drives the cat, `pounce` and `leap` make it pounce over and over from a stand or a sprint, `speedup`, `jump` and `sit` do that after two seconds of running; `slow=0.1` slows time; `turn`, `x`, `z`, `yaw` place it; `orbit`, `pitch`, `distance` place the camera; `prints=0`, `terrain=0`, `sky=0`, `shells=0`, `buildings=0` leave a part out; `shake=0` and `blur=0` turn those off.

For the scare: `auto=peek` goes to the window and looks in, `auto=scare` frightens the right child, `auto=mistake` a wrong one, and `auto=roar` roars outside. `voice=tap` or `voice=roar` changes how it scares, and `seed=7` always gives the same children on the first night. `home=4` starts `auto=peek` or `auto=scare` at another of the twelve windows, numbered from 0 in the order of the list.

For the night: `mode=timed` or `mode=free` skips the splash screen (so does `auto=`), `hour=530` starts the sky at that many minutes after midnight (08:50), `night=60` makes the whole night last that many seconds, and `figures=1` shows the clock.

For the way there: `meet=0`, `meet=1` or `meet=2` brings on fish racks, cairns or a Yule Lad as soon as the cat runs.

`hud=1` shows speed and frame rate, `quality=0`, `1` or `2` fixes the picture quality (full, lighter, lightest), `height=720` sets the most rows drawn, and `sound=0` starts silent.

## How it is laid out

- `crates/world`: terrain, cat movement, prints and the cat's skeleton and skin. `scare.rs` holds the rules of a house and its children, `night.rs` the twelve houses, the clock, grace, pails, bell and score, `stage.rs` the room, the people and how they move. No Bevy, so it can move to another engine.
- `crates/game`: Bevy 0.20 for the window, input and frame loop, with our own WebGPU pipelines and WGSL shaders. `visit.rs` joins the night to the camera, sounds and roars; `props.rs` makes the shapes for the house and people.
- `web`: the page, the gamepad and the settings; `start.mjs` checks the browser and shows loading. `ui.css` holds the colours, type and layout from the Yule Cat design system, `ui.js` fills in what is on screen during play, and `kit.js` is the design system's own drawings, copied in unchanged. `sound.js` makes every sound in the browser; there are no recordings.
- `tools/build_map.py`: makes `assets/map/snaefellsnes.ychm` from ÍslandsDEM. Run it with `uv run tools/build_map.py`; only needed to change the map.
- `tools/place_buildings.py`: makes `assets/map/buildings.txt`, the villages and farms. The file is plain text and can be edited by hand.
- `tools/build_notices.py`: writes the licence notices the Credits link to, `web/licenses.txt` and `web/licenses-rust.html`. Run it with `python3 tools/build_notices.py` after changing dependencies or the Rust version.

## The villages

Buildings follow Iceland around 1900. Merchants' houses have two floors and a loft, with the door in the middle of the front gable. Most village families have a low cottage with a steep roof, and the poorest a tarred hut. Turf farms turn a timber gable to the yard, with their only door and windows, and keep turf walls at the sides. The church has a tower over its door and tall windows down each side. Windows have six panes and white frames, and village plots sit unevenly. Sizes are judged from surviving buildings and photographs, not measured drawings.

Trodden paths in the snow run from door to door, to the church and down to the boats. Boats lie keel up above the shore, near racks of drying fish. Each village has a well, a few garden plots walled
in turf and stone, stacks of peat and a sledge or two, and every farm in open
country has a turf wall round its home field, open where the doors face. All of
this is laid out when the game starts, by `crates/world/src/ground.rs`.

## Different from the design doc

- The map tool is Python, not Rust.
- The cat works out its distance to nearby buildings exactly, instead of reading a stored distance grid.
- Sandur and Hellnar's lit homes are timber houses, and one Sandur home was moved.
- Belly troughs in deep snow are left out.
- A roar in the open costs no grace by itself, unless it sets the church bell humming.
- The window the cat looks through is wider than a real one of 1900, so that the room can be seen.
- There are no sheep or people out of doors yet.
- The scene is drawn at up to 1080 lines, fewer at the lower quality settings, and scaled to the window.

## Credit

Terrain from ÍslandsDEM, © Landmælingar Íslands, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified.

Set in Grenze Gotisch and Old Standard, under the SIL Open Font License, in [`web/fonts/OFL.txt`](web/fonts/OFL.txt).

The libraries the game is built from have their own licences, in [`web/licenses.txt`](web/licenses.txt) and [`web/licenses-rust.html`](web/licenses-rust.html).
