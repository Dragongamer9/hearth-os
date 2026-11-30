# Hearth Forge: Rig it and Animate it (approved Nov 29, 2026; sources: hearth-workspace hearth/mockups/2026-11-29-forge-rig-animate)

Mockups: forge-rig-animate/01-rig.png, forge-rig-animate/02-animate.png, forge-rig-animate/03-any-body.png
Release: next

The owner, Nov 29: rigging (a skeleton and skinning) and move / walk animations in Hearth Forge, "needs to work on
anything from 2 legged things to 10 legged things and whatever else we create"; "Clear up the puppeteer deal"
(Puppeteer: Apache 2.0 code and weights); "Do it"; then "Looks good". Ships as a Hearth Store update of Hearth Forge
(hearth-forge-app), not a Hearth OS release. The boards' top bar and wallpaper are the desktop's.

## Board 1 (01-rig): Rig it

### Title bar
- [ ] HF mark, Hearth Forge, "· Rig it: a skeleton for anything you made"
- [ ] Make / Rig / Animate / Models tabs (the page's own picked)
- [ ] NVIDIA PC · RTX 5070 · 12 GB tag, – ▢ ✕

### Rig a model (left)
- [ ] MODEL: the model to rig (made lately, "made 2 min ago") ▾, and "Or drop a .glb .fbx .obj from anywhere"
- [ ] WHAT IT IS (FORGE LOOKED FOR ITSELF): the body found ("A long body on 10 legs, a head, no tail"), legs a side, joints each, mirrored
- [ ] "Not right? Tell it: …": correcting what it found with words (legs, tail, arms, wings)
- [ ] RIG WITH: UniRig / Puppeteer / Both, keep the better
- [ ] The line under it: UniRig · any shape · 8 GB · MIT · Puppeteer · Apache 2.0
- [ ] HOW IT BENDS: Bones Fewer / Usual / More (with counts)
- [ ] Skin Stiff / Natural / Soft
- [ ] Left and right Mirror / Each its own
- [ ] For O3DE · Noclip / Godot / Unity / Any
- [ ] ✦ Rig it, and "About 40 s on the Nvidia PC · nothing leaves your network"
- [ ] THEN: Animate it · walk, run, idle, turn ›

### The viewport (middle)
- [ ] Model / Model + bones / Bones / Skin weights views
- [ ] ↻ Turn it, Try a pose, Add a bone, Move a joint, Paint weights, Undo
- [ ] The model with its skeleton drawn over it: bones, joints, the root (orange), feet on the floor (green)
- [ ] The hint "Drag to turn it · click a joint to move it · Try a pose bends it to check the skin"
- [ ] The card: name · rigged, bones (legs × joints + spine + head), every point weighted up to 4 bones, feet found on the floor, rigged in N s with which rigger
- [ ] RIGGED tag, the legend (root, feet on the floor, bones), Bend test switch
- [ ] LEGS · PICK ONE TO CHECK ITS SKIN: a button per leg (Left 1 … Right 5), the picked one lit
- [ ] SKIN WEIGHTS · the picked joint: the colour ramp none … all of it, the glow on the model where it pulls
- [ ] "A bad bend? Paint weights or Smooth this leg"

### Skeleton (right)
- [ ] The skeleton tree: root, spine, neck · head · jaw, each side's legs (hip, knee, foot), the picked bone lit, mirrored side
- [ ] NAMES: Bone names Plain / Mixamo / Unreal
- [ ] SEND IT TO: Noclip Protocol (O3DE) · .fbx rigged, Godot · .glb rigged · Gravesleep, Hearth 3D, Save as… .glb .fbx
- [ ] RIGGED LATELY: name · legs · bones

## Board 2 (02-animate): Animate it

### Left
- [ ] The model's name and "10 legs · 41 bones · rigged with UniRig"
- [ ] ITS MOVES: each move with ▶, its length and loop, made / making N% / waiting; the picked one lit
- [ ] + Walk-type move, + From words, + From a video
- [ ] MAKE A MOVE FROM WORDS (PUPPETEER + WAN 2.2): the words box
- [ ] "Forge films your model doing it (Wan 2.2), then fits the rig to the film (Puppeteer). Or drop your own video."
- [ ] ✦ Make this move, and "About 6 min on the Nvidia PC · nothing leaves your network"

### The viewport
- [ ] Model / Model + bones / Bones
- [ ] ▶ Play, Speed 1×, Floor (flat, stairs…) ▾, Follow it, Onion skin
- [ ] The move playing on the model, bones over it, the frames before as faint copies (onion skin)
- [ ] The hint: the move, step N of M, "feet stay planted (green) while the others swing"
- [ ] WALK tag, the gait line (Wave gait · 3 legs up at a time · speed), Feet stick to the floor switch
- [ ] WHICH FEET ARE DOWN (GREEN) THROUGH ONE STEP: a bar per leg, the now line, "drag a bar to change when that leg steps"
- [ ] TIMELINE · the move: its keys and the now line

### How it walks (right)
- [ ] Gait Wave / Ripple / Tripod, and "Picked for 10 legs · 2 legs: steps · 4: trot · 6+: wave"
- [ ] Speed (m/s)
- [ ] Stride Short / Usual / Long
- [ ] Lift feet Low / Usual / High
- [ ] Body Steady / Sways / Bobs
- [ ] Feel Calm / Creepy / Hurt
- [ ] TWO-LEGGED ONES TOO: real motion-capture walks put onto their own skeleton
- [ ] SEND IT TO: Noclip Protocol (O3DE) · .fbx + N moves, Godot · .glb + moves · Gravesleep, Save as… .glb .fbx · each move named
- [ ] "Moves are named Idle, Walk, Run, Turn left… so games find them"

### Under it all
- [ ] Gaits made for any number of legs: 2 steps, 4 trot, 6 tripod, 6+ wave / ripple, with the feet planted by IK
- [ ] No legs: slither (a wave down the spine); wings: hop, flap, glide; arms only: reach and pull
- [ ] Moves from words: Wan 2.2 films the model, Puppeteer fits the rig to the film; moves from your own video

## Board 3 (03-any-body): every kind of body
- [ ] "Your rigged models" and "Forge finds the body itself: legs, arms, wings, tails, heads, or none · then picks how it moves"
- [ ] A card per rigged model: its picture with the skeleton, name, RIGGED, what it has, bones, "Moves as", its moves
- [ ] Two legs and two arms (SCP agent): steps, motion capture · Idle Walk Run Crouch Aim Die
- [ ] Four legs (mech walker): trot · Idle Walk Run Turn Fire
- [ ] Six legs (vent beetle): tripod · Idle Scuttle Run Flip over
- [ ] Eight legs (ceiling spider): wave · Idle Walk Lunge Climb Drop
- [ ] Ten legs (Backrooms crawler): wave · Idle Walk Run Turn Crawl up a wall Rear up
- [ ] No legs (ceiling eel): slither · Idle Slither Strike Coil
- [ ] Two legs and two wings (stairwell crow): hop, flap, glide · Idle Hop Take off Fly Land
- [ ] Six arms, no legs (pipe tendril): reaches and pulls · Idle Reach Grab Pull itself
- [ ] Something new? Tell Forge how it moves: the examples, the words box, ✦ Rig and animate it
