# Hearth Forge: the generators (approved Dec 19, 2026; sources: hearth-workspace hearth/mockups/2026-12-19-forge-generators)

Mockups: forge-generators/01-characters.png, forge-generators/02-clothing.png, forge-generators/03-weapons-items.png, forge-generators/04-monsters.png
Release: next

The owner, Dec 19: "Can we make a Character Generator and make a clothing and items and weapons, and monster
generator?"; he chose both ways (type it and AI makes it, and random + sliders from parts), all four inside Hearth
Forge, AI on his Nvidia PC first with Tripo3D as the backup; then "Yep let's do it". Ships as a Hearth Store update of
Hearth Forge (hearth-forge-app), not a Hearth OS release. The boards' top bar and wallpaper are the desktop's. Rolling
runs on the device Forge is open on (the built-in helper, helper/forge_gen.py), Make on the Nvidia PC's service.
Characters and clothing are built from the anime game's character creator parts (hearth-engine hearth-charmaker).
Every character is an adult and always clothed.

## On every board

- [x] The tabs under the title bar: Make a model · Characters · Clothing · Weapons & items · Monsters · All models (the open one lit) — hosts/hearth-ui/apps/forge/src/gen.rs: "pub fn tabs_row"
- [x] NVIDIA PC · RTX 5070 · 12 GB (the service's card) and TRIPO3D BACKUP · 2,275 CREDITS (Tripo3D's own balance) (Liquid Glass look, Dec 20) — hosts/hearth-ui/apps/forge/src/glass.rs: "format!(\"{} · {card} · {} GB · {doing}\", host(a), a.vram_gb())"
- [x] Type it (AI) / Random + sliders / Both (what the left side shows; kept per generator) — hosts/hearth-ui/apps/forge/src/gen.rs: "Type it (AI)"
- [x] Describe it: the words, kept as a draft per generator — hosts/hearth-ui/apps/forge/src/gen.rs: "Describe it"
- [x] The lock beside each piece and slider (🔒 kept on Roll, 🔓 rolled) — hosts/hearth-ui/apps/forge/src/gen.rs: "ui::G::Lock"
- [x] 🎲 Roll 6: six new ones from parts at once, on this device, free; locked parts kept — hosts/hearth-ui/apps/forge/src/gen.rs: "Roll 6"
- [x] ✦ Make …: made by AI on the Nvidia PC's service (words → picture → Hunyuan3D 2.0), free (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "On the Nvidia PC: words → picture → model…"
- [x] "Roll: from parts, instant and free · Make: AI on the Nvidia PC first, free" — hosts/hearth-ui/apps/forge/src/gen.rs: "Roll: from parts, instant and free · Make: AI on the Nvidia PC first, free"
- [x] If the PC is off: Tripo3D (your key) · this one N credits, asked first (its cost asked before it's spent) (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "The Nvidia PC isn't reachable. Make it with Tripo3D for {cost} credits?"
- [x] Viewport views: Real / Clay / Wire / Textures (the creator's own turn for drawn ones; needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Some((d, it)) if drawn && view == \"textures\""
- [x] ↻ Turn it · Light: stage ▾ · Make again · Change it with words… (the creator's own turn for drawn ones; needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "fn want_turn(a: &mut App, g: &'static str)"
- [x] Drag to turn it · scroll to zoom (the model drawn in Forge's own viewport) (the creator's own turn for drawn ones; needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "GMsg::DragTo(x) =>"
- [x] The card at the top right: its name, what it is, its numbers (faces, textures) and how it was made — hosts/hearth-ui/apps/forge/src/gen.rs: "s(&cd, "
- [x] The state at the bottom left: READY / MAKING with each step / DONE with each step's time — hosts/hearth-ui/apps/forge/src/gen.rs: "Shape {:.1} s · rig {:.1} s · moves {:.1} s"
- [x] Send it to: each target writes the made thing where that target reads it (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Saved: {out}"
- [x] Rolled · pick one, lock what you like, roll again: the six as pictures, the picked one lit (Liquid Glass: Rolled, Made lately) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] Every made thing kept in ~/Hearth/Forge/<kind> with its words, locks and settings — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def kind_dir(kind):"
- [x] The credit line: generators: AI from your words (Hunyuan3D on the Nvidia PC first, Tripo3D if it's off) and Random + sliders from parts (instant, free) — hosts/hearth-ui/apps/forge/src/gen.rs: "generators: AI from your words (Hunyuan3D on the Nvidia PC first"

## Board 1 (01-characters): Characters

- [x] Make a character — hosts/hearth-ui/apps/forge/src/gen.rs: "Make a character"
- [x] Describe it, and "AI picks the hair, outfit, body and colours from your words, and makes any piece the parts don't have" — hosts/hearth-ui/apps/forge/src/gen.rs: "AI picks the hair"
- [x] The words read into the creator's choices (hair length and style, colours, eyes, outfit kind, ears, tail, wings, horns, body) — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def from_words(kind, text, base=None):"
- [x] A piece the parts don't have made by Forge from the words and worn by the character (needs testing on a device) — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def adopt_piece(s, made):"
- [x] Kind: Human / Elf / Beastkin / Demon / Dragonkin / Any (each its own ears, horns, tail, wings and colours) — hosts/hearth-ui/apps/forge/src/gen.rs: "characterKinds"
- [x] Lock what you like · roll the rest: Hair (style and its two colours), Outfit ▾, Face (and eye colour), Extras ▾ — hosts/hearth-ui/apps/forge/src/gen.rs: "Lock what you like · roll the rest"
- [x] Body: Height (5 ft 6 in), Build (slim), Bust (1.30), Hips (1.00), each with its lock — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, "
- [x] How wild: Variety (how far a roll strays) — hosts/hearth-ui/apps/forge/src/gen.rs: "How wild"
- [x] Always an adult · always clothed (no roll or word can make it otherwise) — hosts/hearth-ui/apps/forge/src/gen.rs: "Always an adult · always clothed"
- [x] Make the character — hosts/hearth-ui/apps/forge/src/gen.rs: "the character"
- [x] Whole body / Face — hosts/hearth-ui/apps/forge/src/gen.rs: "Whole body / Face"
- [x] The character in the viewport, rendered by the character creator — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "'--shot', out, spec + '+portrait'"
- [x] Card: name · kind; hair, outfit, extras; Rigged (VRoid bones) · face shapes · hair, skirt, tail and chest swing; VRM · faces · textures; Rolled in N s · nothing paid — hosts/hearth-ui/apps/forge/src/gen.rs: "Rolled {} · nothing paid"
- [x] READY · All parts from your packs · no AI needed this time — hosts/hearth-ui/apps/forge/src/gen.rs: "All parts from your packs · no AI needed this time"
- [x] Physics (a switch: the swing shown on the turning character) (the creator's own turn for drawn ones; needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Physics shown on the turning character"
- [x] Made from: Base · Hair (its pack) · Outfit (its pack) · extras · colours — hosts/hearth-ui/apps/forge/src/gen.rs: ", 13.0, p.text)"
- [x] Name and story (optional): Name ↻ · Kind · Class ▾ · Voice ▾ · Story ↻ (a few lines written for them) — hosts/hearth-ui/apps/forge/src/gen.rs: "Name and story (optional)"
- [x] Send it to: Character creator · keep editing (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Character creator · keep editing"
- [x] Send it to: Anime game · people (NPCs) (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · people (NPCs)"
- [x] Send it to: Anime game · your hero (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · your hero"
- [x] Send it to: Hearth 3D · open and keep working (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Hearth 3D · open and keep working"
- [x] Send it to: Save as… .vrm .glb — hosts/hearth-ui/apps/forge/src/gen.rs: "Save as… .vrm .glb"
- [x] The six rolled characters as pictures with their names (Liquid Glass: Rolled, Made lately) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"

## Board 2 (02-clothing): Clothing

- [x] Make clothing — hosts/hearth-ui/apps/forge/src/gen.rs: "Make clothing"
- [x] Describe it, and "AI makes each piece as a real 3D garment and fits it to our body; the parts fill in what it skips" — hosts/hearth-ui/apps/forge/src/gen.rs: "AI makes each piece as a real 3D garment and fits it t"
- [x] An AI-made garment fitted to the creator's body (skinned to its bones, follows its sliders) (needs testing on a device) — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def wear_garment(glb, piece, out):"
- [x] An outfit is made and worn whole: Top, Bottom, Legs, Feet, Neck, Head, each with its lock and ▾ (the piece from any outfit pack) — hosts/hearth-ui/apps/forge/src/gen.rs: "An outfit is made and worn whole"
- [x] Pieces from different outfits worn together as one outfit — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def outfit_spec(c, base_rec=None):"
- [x] Style: Goth / Fantasy / Armour / School / Casual / Kimono — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, "
- [x] Material: Cotton / Satin / Leather / Lace / Metal (how the cloth looks) — hosts/hearth-ui/apps/forge/src/gen.rs: "Material"
- [x] Pattern and colours: Plain / Stripes / Plaid / Floral and three colours — hosts/hearth-ui/apps/forge/src/gen.rs: "Pattern and colours"
- [x] Frills, Skirt length, Wear (each with its lock) — hosts/hearth-ui/apps/forge/src/gen.rs: "Skirt length"
- [x] Make the outfit — hosts/hearth-ui/apps/forge/src/gen.rs: "the outfit"
- [x] On: (a character) ▾ (who it's shown on) — hosts/hearth-ui/apps/forge/src/gen.rs: "On: {} ▾"
- [x] The outfit on the character in the viewport — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "spec = outfit_spec(st, on)"
- [x] Card: name · N pieces · worn whole; fitted to our body (height, bust, hips); skirt, ribbons and lace swing; materials — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "'line4': 'Real materials: %s · %s · %s'"
- [x] MAKING: each piece ✓ as it's done · N of 6 · time left (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "{} \u00b7 {} of 6 \u00b7 about {left:.0} min left"
- [x] Try it on everyone (a switch) — hosts/hearth-ui/apps/forge/src/gen.rs: "Try it on everyone"
- [x] Its materials (PBR): the outfit's own maps — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def maps(d):"
- [x] Fit check: each saved character ✓ or what's wrong; no skin through the cloth; nothing clips at the knees (needs testing on a device) — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def fitcheck(d, chars):"
- [x] Send it to: Character creator · Outfit list (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Character creator · Outfit list"
- [x] Send it to: Anime game · shop and loot (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · shop and loot"
- [x] Send it to: Pack: my clothing (a mod others can use) (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Pack: my clothing (a mod others can use)"
- [x] Send it to: Save as… .vrm .glb — hosts/hearth-ui/apps/forge/src/gen.rs: "Save as… .vrm .glb"
- [x] The six rolled outfits as pictures with their names (Liquid Glass: Rolled, Made lately) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] "Every outfit kept in ~/Hearth/Forge/clothing and shows up in the creator's Outfit tab" — hosts/hearth-ui/apps/forge/src/gen.rs: "Every outfit kept in ~/Hearth/Forge/clothing and shows up in the creator's Outfit tab"

## Board 3 (03-weapons-items): Weapons & items

- [x] Make weapons and items — hosts/hearth-ui/apps/forge/src/gen.rs: "Make weapons and items"
- [x] Weapon: Sword / Greatsword / Dagger / Spear / Axe / Bow / Staff / More ▾ (shield, hammer, scythe, wand, gun) — hosts/hearth-ui/apps/forge/src/gen.rs: "Greatsword"
- [x] Item: Potion / Ring / Amulet / Key / Chest / Scroll / Food — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "'Potion'"
- [x] Shape: Length (3 ft 2 in), Blade width (2 in), Curve, Guard, Grip, each with its lock (the kind's own sliders for the others) — hosts/hearth-ui/apps/forge/src/gen.rs: "Blade width"
- [x] Made of: (blade · guard · grip) ▾ — hosts/hearth-ui/apps/forge/src/gen.rs: "Made of"
- [x] Rarity: Common / Rare / Epic / Legendary / Mythic (finer detail, gems, glow) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, "
- [x] Element: None / Fire / Ice / Lightning / Dark / Holy (its colour and glow) — hosts/hearth-ui/apps/forge/src/gen.rs: "Element"
- [x] Engraving, Gems (each with its lock) — hosts/hearth-ui/apps/forge/src/gen.rs: "Engraving"
- [x] Describe it ("Or just say it: …") — hosts/hearth-ui/apps/forge/src/gen.rs: "Or just say it"
- [x] Make the weapon — hosts/hearth-ui/apps/forge/src/gen.rs: "the weapon"
- [x] In a hand: (a character) ▾ — hosts/hearth-ui/apps/forge/src/gen.rs: "In a hand: {} ▾"
- [x] The weapon in the viewport, made from parts by the helper — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def build_weapon(s):"
- [x] Card: name; rarity · element · hands; length · weight (lb) · faces; glow; Rolled in N s · nothing paid — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def weapon_numbers(s, m):"
- [x] READY · Grip point and swing arc set for the fighting — hosts/hearth-ui/apps/forge/src/gen.rs: "Grip point and swing arc set for the fighting"
- [x] Show the glow (a switch) — hosts/hearth-ui/apps/forge/src/gen.rs: "Show the glow"
- [x] In the game: Attack, Speed (swings a second), element damage, Skill ↻ — hosts/hearth-ui/apps/forge/src/gen.rs: "swings a second"
- [x] Where it shows up: Drops from (rank, floors), Shop, Price if sold, Description ↻ — hosts/hearth-ui/apps/forge/src/gen.rs: "Where it shows up"
- [x] Send it to: Anime game · loot and shops (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · loot and shops"
- [x] Send it to: Anime game · your hero's hand (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · your hero"
- [x] Send it to: Hearth 3D · open and keep working (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Hearth 3D · open and keep working"
- [x] Send it to: Save as… .glb .fbx — hosts/hearth-ui/apps/forge/src/gen.rs: "Save as… .glb .fbx"
- [x] The six rolled weapons as pictures with their names (Liquid Glass: Rolled, Made lately) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] "Rolling makes the shape from parts at once; AI adds the fine detail (Make) when you want it" — hosts/hearth-ui/apps/forge/src/gen.rs: "Rolling makes the shape from parts at once; AI adds the fine detail (Make) when you want i"

## Board 4 (04-monsters): Monsters

- [x] Make monsters — hosts/hearth-ui/apps/forge/src/gen.rs: "Make monsters"
- [x] Describe it, and under it what makes it (Dec 21, 2026, the owner: "Yes do it for the monsters"; the board's line "AI makes the body; the generator gives it legs, a rig, its moves and its numbers" became what the AI does now) — hosts/hearth-ui/apps/forge/src/gen.rs: "AI draws it, makes it in 3D with real textures, rigs it and gives it its moves; the numbers come from these settings"
- [x] Body: 2 legs / 4 legs / 6 / 8 legs / 10 / Snake / Slime / Flying — hosts/hearth-ui/apps/forge/src/gen.rs: "strs(k, "
- [x] Kind: (24 kinds) ▾ — hosts/hearth-ui/apps/forge/src/gen.rs: "kinds ▾"
- [x] Parts: Horns, Wings, Tail, Extra eyes, Fangs, Armour plates, Spikes, Pincers — hosts/hearth-ui/apps/forge/src/gen.rs: "Armour plates"
- [x] Skin: Scales / Fur / Chitin / Bone / Stone / Slime — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "'Chitin'"
- [x] Size (6 ft across), Scary, each with its lock — hosts/hearth-ui/apps/forge/src/gen.rs: "\"scary\", \"Scary\""
- [x] Rank: F / E / D / C / B / A / S / SS — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, "
- [x] Make the monster — hosts/hearth-ui/apps/forge/src/gen.rs: "the monster"
- [x] ▶ Walk — hosts/hearth-ui/apps/forge/src/gen.rs: "▶ Walk"
- [x] The monster in the viewport, made by AI on the Nvidia PC by default (Dec 21, 2026) and shown as its real textured model; from parts by the helper as Quick sketch — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def build_monster(s):"
- [x] Card: name; rank · body · size; rigged · moves; skin with real materials; how it was made — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def monster_numbers(s, m):"
- [x] DONE · Shape · textures · rig · moves, each with its time — hosts/hearth-ui/apps/forge/src/gen.rs: "Shape {:.1} s · rig {:.1} s · moves {:.1} s"
- [x] Idle / Walk / Run / Attack / Hit / Die (each move played in the viewport) — hosts/hearth-ui/apps/forge/src/gen.rs: "Attack"
- [x] Every monster rigged and given its moves (Forge's own Rig it and Animate it) — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "def rig_and_move(d):"
- [x] In the game: Level and health, Attacks, Weak to, Lives on — hosts/hearth-ui/apps/forge/src/gen.rs: "Level and health"
- [x] Drops: its drops, a weapon made in Weapons & items ›, XP and gold — hosts/hearth-ui/apps/forge/src/gen.rs: "made in Weapons & items ›"
- [x] Send it to: Anime game · labyrinth monsters (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · labyrinth monsters"
- [x] Send it to: Anime game · reborn as (play as it) (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Anime game · reborn as (play as it)"
- [x] Send it to: Noclip Protocol (O3DE) · .fbx (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Noclip Protocol (O3DE) · .fbx"
- [x] Send it to: Hearth 3D · open and keep working (needs testing on a device) — hosts/hearth-ui/apps/forge/src/gen.rs: "Hearth 3D · open and keep working"
- [x] Send it to: Save as… .glb .fbx — hosts/hearth-ui/apps/forge/src/gen.rs: "Save as… .glb .fbx"
- [x] The six rolled monsters as pictures with their names (Liquid Glass: Rolled, Made lately) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] "Every monster kept in ~/Hearth/Forge/monsters with its rig, moves and numbers" — hosts/hearth-ui/apps/forge/src/gen.rs: "Every monster kept in ~/Hearth/Forge/monsters with its rig, moves and numbers"
