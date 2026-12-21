# Hearth Forge: Rig it and Animate it (approved Nov 29, 2026; sources: hearth-workspace hearth/mockups/2026-11-29-forge-rig-animate)

Mockups: forge-rig-animate/01-rig.png, forge-rig-animate/02-animate.png, forge-rig-animate/03-any-body.png
Release: next

The owner, Nov 29: rigging (a skeleton and skinning) and move / walk animations in Hearth Forge, "needs to work on
anything from 2 legged things to 10 legged things and whatever else we create"; "Clear up the puppeteer deal"
(Puppeteer: Apache 2.0 code and weights); "Do it"; then "Looks good". Ships as a Hearth Store update of Hearth Forge
(hearth-forge-app), not a Hearth OS release. The boards' top bar and wallpaper are the desktop's.

## Board 1 (01-rig): Rig it

### Title bar
- [x] HF mark, Hearth Forge, "· Rig it: a skeleton for anything you made" (Liquid Glass look, Dec 20) — hosts/hearth-ui/apps/forge/src/glass.rs: "w::mark(\"HF\""
- [x] Make / Rig / Animate / Models tabs (the page's own picked) — hosts/hearth-ui/apps/forge/src/rig.rs: "(\"Animate\".into(), on(\"animate\")"
- [x] NVIDIA PC · RTX 5070 · 12 GB tag, – ▢ ✕ (Liquid Glass look, Dec 20) — hosts/hearth-ui/apps/forge/src/glass.rs: "format!(\"{} · {card} · {} GB · {doing}\", host(a), a.vram_gb())"

### Rig a model (left)
- [x] MODEL: the model to rig (made lately, "made 2 min ago") ▾, and "Or drop a .glb .fbx .obj from anywhere" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Or drop a .glb .fbx .obj from anywhere\""
- [x] WHAT IT IS (FORGE LOOKED FOR ITSELF): the body found ("A long body on 10 legs, a head, no tail"), legs a side, joints each, mirrored — hosts/hearth-ui/apps/forge/src/rig.rs: "\"What it is (Forge looked for itself)\""
- [x] "Not right? Tell it: …": correcting what it found with words (legs, tail, arms, wings) — hosts/hearth-ui/apps/forge/src/rig.rs: "\"it has 12 legs and a tail\""
- [x] RIG WITH: UniRig / Puppeteer / Both, keep the better — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Both, keep the better\""
- [x] The line under it: UniRig · any shape · 8 GB · MIT · Puppeteer · Apache 2.0 — hosts/hearth-ui/apps/forge/src/rig.rs: "\"UniRig · any shape · 8 GB · MIT · Puppeteer · Apache 2.0\""
- [x] HOW IT BENDS: Bones Fewer / Usual / More (with counts) — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Fewer"
- [x] Skin Stiff / Natural / Soft — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Stiff"
- [x] Left and right Mirror / Each its own — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Each its own\""
- [x] For O3DE · Noclip / Godot / Unity / Any — hosts/hearth-ui/apps/forge/src/rig.rs: "\"O3DE · Noclip\""
- [x] ✦ Rig it, and "About 40 s on the Nvidia PC · nothing leaves your network" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"About 40 s on the Nvidia PC · nothing leaves your network\""
- [x] THEN: Animate it · walk, run, idle, turn › — hosts/hearth-ui/apps/forge/src/rig.rs: "Animate it · walk, run, idle, turn"

### The viewport (middle)
- [x] Model / Model + bones / Bones / Skin weights views — hosts/hearth-ui/apps/forge/src/rig.rs: "(\"weights\", \"Skin weights\")"
- [x] ↻ Turn it, Try a pose, Add a bone, Move a joint, Paint weights, Undo — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Paint weights\""
- [x] The model with its skeleton drawn over it: bones, joints, the root (orange), feet on the floor (green) — hosts/hearth-ui/apps/forge/src/rig.rs: "\"feet on the floor\""
- [x] The hint "Drag to turn it · click a joint to move it · Try a pose bends it to check the skin" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Drag to turn it · click a joint to move it · Try a pose bends it to check the skin\""
- [x] The card: name · rigged, bones (legs × joints + spine + head), every point weighted up to 4 bones, feet found on the floor, rigged in N s with which rigger — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Every point weighted · up to {} bones each\""
- [x] RIGGED tag, the legend (root, feet on the floor, bones), Bend test switch — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Bend test\""
- [x] LEGS · PICK ONE TO CHECK ITS SKIN: a button per leg (Left 1 … Right 5), the picked one lit — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Legs · pick one to check its skin\""
- [x] SKIN WEIGHTS · the picked joint: the colour ramp none … all of it, the glow on the model where it pulls — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Skin weights · {sj_name}\""
- [x] "A bad bend? Paint weights or Smooth this leg" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Smooth this leg\""

### Skeleton (right)
- [x] The skeleton tree: root, spine, neck · head · jaw, each side's legs (hip, knee, foot), the picked bone lit, mirrored side — hosts/hearth-ui/apps/forge/src/rig.rs: "\"mirrored\".to_string()"
- [x] NAMES: Bone names Plain / Mixamo / Unreal — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Mixamo\""
- [x] SEND IT TO: Noclip Protocol (O3DE) · .fbx rigged, Godot · .glb rigged · Gravesleep, Hearth 3D, Save as… .glb .fbx — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Noclip Protocol (O3DE) · .fbx rigged\""
- [x] RIGGED LATELY: name · legs · bones — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Rigged lately\""

## Board 2 (02-animate): Animate it

### Left
- [x] The model's name and "10 legs · 41 bones · rigged with UniRig" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"{} · {} bones · rigged with {}\""
- [x] ITS MOVES: each move with ▶, its length and loop, made / making N% / waiting; the picked one lit — hosts/hearth-ui/apps/forge/src/rig.rs: "\"{} · making {}%\""
- [x] + Walk-type move, + From words, + From a video — hosts/hearth-ui/apps/forge/src/rig.rs: "\"+ From a video\""
- [x] MAKE A MOVE FROM WORDS (PUPPETEER + WAN 2.2): the words box — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Make a move from words (Puppeteer + Wan 2.2)\""
- [x] "Forge films your model doing it (Wan 2.2), then fits the rig to the film (Puppeteer). Or drop your own video." — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Forge films your model doing it (Wan 2.2), then fits the rig to the film (Puppeteer). Or drop your own video.\""
- [x] ✦ Make this move, and "About 6 min on the Nvidia PC · nothing leaves your network" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"About 6 min on the Nvidia PC · nothing leaves your network\""

### The viewport
- [x] Model / Model + bones / Bones — hosts/hearth-ui/apps/forge/src/rig.rs: "[(\"model\", \"Model\"), (\"both\", \"Model + bones\"), (\"bones\", \"Bones\")]"
- [x] ▶ Play, Speed 1×, Floor (flat, stairs…) ▾, Follow it, Onion skin — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Onion skin\""
- [x] The move playing on the model, bones over it, the frames before as faint copies (onion skin) — hosts/hearth-ui/apps/forge/src/rig.rs: "o.onion = onion;"
- [x] The hint: the move, step N of M, "feet stay planted (green) while the others swing" — hosts/hearth-ui/apps/forge/src/rig.rs: "feet stay planted"
- [x] WALK tag, the gait line (Wave gait · 3 legs up at a time · speed), Feet stick to the floor switch — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Feet stick to the floor\""
- [x] WHICH FEET ARE DOWN (GREEN) THROUGH ONE STEP: a bar per leg, the now line, "drag a bar to change when that leg steps" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"drag a bar to change when that leg steps\""
- [x] TIMELINE · the move: its keys and the now line — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Timeline · {}\""

### How it walks (right)
- [x] Gait Wave / Ripple / Tripod, and "Picked for 10 legs · 2 legs: steps · 4: trot · 6+: wave" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Picked for {legs} legs · 2 legs: steps · 4: trot · 6+: wave\""
- [x] Speed (m/s) — hosts/hearth-ui/apps/forge/src/rig.rs: "m/s"
- [x] Stride Short / Usual / Long — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Short"
- [x] Lift feet Low / Usual / High — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Lift feet\""
- [x] Body Steady / Sways / Bobs — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Steady"
- [x] Feel Calm / Creepy / Hurt — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Calm"
- [x] TWO-LEGGED ONES TOO: real motion-capture walks put onto their own skeleton — hosts/hearth-ui/apps/forge/src/rig.rs: "\"People and humanoids can use real motion-capture walks, put onto their own skeleton\""
- [x] SEND IT TO: Noclip Protocol (O3DE) · .fbx + N moves, Godot · .glb + moves · Gravesleep, Save as… .glb .fbx · each move named — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Save as… .glb .fbx · each move named\""
- [x] "Moves are named Idle, Walk, Run, Turn left… so games find them" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Moves are named Idle, Walk, Run, Turn left… so games find them\""

### Under it all
- [x] Gaits made for any number of legs: 2 steps, 4 trot, 6 tripod, 6+ wave / ripple, with the feet planted by IK — hosts/hearth-ui/apps/forge/helper/forge_gait.py: "FABRIK, bone lengths kept"
- [x] No legs: slither (a wave down the spine); wings: hop, flap, glide; arms only: reach and pull — hosts/hearth-ui/apps/forge/helper/forge_gait.py: "down the spine (slither)"
- [x] Moves from words: Wan 2.2 films the model, Puppeteer fits the rig to the film; moves from your own video — hosts/hearth-ui/apps/forge/helper/forge_rig.py: "def video_move"

## Board 3 (03-any-body): every kind of body
- [x] "Your rigged models" and "Forge finds the body itself: legs, arms, wings, tails, heads, or none · then picks how it moves" — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Forge finds the body itself: legs, arms, wings, tails, heads, or none · then picks how it moves\""
- [x] A card per rigged model: its picture with the skeleton, name, RIGGED, what it has, bones, "Moves as", its moves — hosts/hearth-ui/apps/forge/src/rig.rs: "format!(\"Moves as: {}\", moves_as(&b))"
- [x] Two legs and two arms (SCP agent): steps, motion capture · Idle Walk Run Crouch Aim Die — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Steps · motion capture\".into()"
- [x] Four legs (mech walker): trot · Idle Walk Run Turn Fire — hosts/hearth-ui/apps/forge/src/rig.rs: "\"trot\" => \"Trot\".into()"
- [x] Six legs (vent beetle): tripod · Idle Scuttle Run Flip over — hosts/hearth-ui/apps/forge/src/rig.rs: "\"tripod\" => \"Tripod\".into()"
- [x] Eight legs (ceiling spider): wave · Idle Walk Lunge Climb Drop — hosts/hearth-ui/apps/forge/src/rig.rs: "_ => \"Wave\".into()"
- [x] Ten legs (Backrooms crawler): wave · Idle Walk Run Turn Crawl up a wall Rear up — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Ten legs\""
- [x] No legs (ceiling eel): slither · Idle Slither Strike Coil — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Slither (waves down the spine)\".into()"
- [x] Two legs and two wings (stairwell crow): hop, flap, glide · Idle Hop Take off Fly Land — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Hop · flap · glide\".into()"
- [x] Six arms, no legs (pipe tendril): reaches and pulls · Idle Reach Grab Pull itself — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Reaches and pulls\".into()"
- [x] Something new? Tell Forge how it moves: the examples, the words box, ✦ Rig and animate it — hosts/hearth-ui/apps/forge/src/rig.rs: "\"✦ Rig and animate it\""
