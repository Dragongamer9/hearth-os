# Hearth Forge: the Liquid Glass look on every page (approved Dec 20, 2026; sources: hearth-workspace hearth/mockups/2026-12-20-forge-facelift)

Mockups: forge-liquid-glass/01-make.png, forge-liquid-glass/02-characters.png, forge-liquid-glass/03-clothing.png, forge-liquid-glass/04-weapons.png, forge-liquid-glass/05-monsters.png, forge-liquid-glass/06-models.png, forge-liquid-glass/07-rig.png, forge-liquid-glass/08-animate.png, forge-liquid-glass/09-settings.png
Release: next

The owner, Dec 20: "I think Hearth Forge Needs a new look / Facelift", all pages; of the three looks he picked "the liquid
glass aproach", then "lets do it" for every page drawn in it. Ships as a Hearth Store update of Hearth Forge
(hearth-forge-app), not a Hearth OS release. Every part of today's Forge is kept (PARTS.md in the sources). The boards'
headings fell back to a serif font (Google Fonts was blocked where they were drawn): the app uses its own font. The
boards' text is followed (Real (PBR), the US measurements, "Send it to" rows as name and what it makes). Added on top of
the boards, at the owner's request the same day: the finished model itself in the viewport and Open in viewer.

## Everywhere (every board)

- [x] The model fills the window behind everything; the controls float over it on glass — hosts/hearth-ui/apps/forge/src/glass.rs: "iced::widget::stack![backdrop(a, pg.stage), fg]"
- [x] Glass panels: rounded, a rim of light, a soft shadow, see-through over the model (shared: hearth_ui::ui::float_panel) — hosts/hearth-ui/src/ui.rs: "pub fn float_panel(p: Pal, glass: Option<f32>, radius: f32)"
- [x] Glass on or off, Reduce see-through, Panel transparency Solid and Solid glass on battery followed (solid panels then), no Firebox needed — hosts/hearth-ui/src/theme.rs: "pub fn panel_glass_alpha(d: &Map<String, Value>) -> Option<f32>"
- [x] Light or dark and the accent followed (a light look: the state line under the model sits on glass) — hosts/hearth-ui/apps/forge/src/glass.rs: "if a.p.dark { shield(container(bottom)"
- [x] Clicking or dragging on glass never turns the model under it; the model turns wherever no glass is — hosts/hearth-ui/apps/forge/src/glass.rs: "mouse_area(el).on_press(Msg::Nothing).interaction(mouse::Interaction::Idle)"
- [x] Top bar: one long glass pill — hosts/hearth-ui/apps/forge/src/glass.rs: "panel(a, bar, 0.0, 999.0)"
- [x] Top bar: the HF icon and "Hearth Forge" — hosts/hearth-ui/apps/forge/src/glass.rs: "w::mark(\"HF\", \"or\", 32.0), if narrow { \"\" } else { \"Hearth Forge\" }"
- [x] Top bar: the page switch Make · Rig · Animate · Models (the open one a light pill) — hosts/hearth-ui/apps/forge/src/glass.rs: "(\"Make\".into(), on(\"make\"), Msg::Page(\"make\")), (\"Rig\".into(), on(\"rig\"), Msg::Page(\"rig\"))"
- [x] Top bar: the PC on the Hearth network, live from its service: its name · card · memory · ready / making / waiting while you play (green), or not reachable — hosts/hearth-ui/apps/forge/src/glass.rs: "format!(\"{} · {card} · {} GB · {doing}\", host(a), a.vram_gb())"
- [x] The service says its PC's own name (the top bar's "chris-hearth.hearth") — hosts/hearth-ui/apps/forge/helper/hearth-forge.py: "'host': os.uname().nodename"
- [x] Top bar: the window's round glass buttons – ▢ ✕ (dots or squares if Describe it set them) — hosts/hearth-ui/src/describe.rs: "pub fn title_bar_glass<'a, M: Clone + 'a>"
- [x] Top bar: drag it to move the window, double-click to maximize, right-click for Describe it — hosts/hearth-ui/src/describe.rs: "title_bar_any(p, d, mark, title, middle, m, Color::TRANSPARENT, open, Some(glass))"
- [x] The page's subtitle kept (the window's own title) — hosts/hearth-ui/apps/forge/src/main.rs: ".title(|a: &App| format!(\"Hearth Forge {}\", subtitle(a.page)))"
- [x] Kind tabs in a glass pill: Make a model · Characters · Clothing · Weapons & items · Monsters · All models (the open one lit) — hosts/hearth-ui/apps/forge/src/glass.rs: "items.push((\"All models\".into(), matches!(a.page, \"models\" | \"made\" | \"waiting\" | \"settings\"), Msg::Page(\"models\")));"
- [x] The credit line small at the bottom right — hosts/hearth-ui/apps/forge/src/glass.rs: "container(row![t(\"Hearth Forge · \", 11.0, p.muted)"
- [x] A left panel that scrolls when it's taller than the window, its big button pinned at its foot — hosts/hearth-ui/apps/forge/src/glass.rs: "pub fn scroll_foot<'a>(id: &'static str, body: E<'a>, foot: Option<E<'a>>) -> E<'a>"
- [x] The view bar over the model in a glass panel; its tools wrap onto a second line where the middle is narrow — hosts/hearth-ui/apps/forge/src/glass.rs: "r.wrap().vertical_spacing(6.0).into()"
- [x] The glass note "Drag to turn it…" and the model's glass card over it — hosts/hearth-ui/apps/forge/src/glass.rs: "pub fn note<'a>(a: &App, s: impl Into<String>) -> E<'a>"
- [x] The cards under the model in one glass panel — hosts/hearth-ui/apps/forge/src/glass.rs: "c = c.push(shield(panel(a, b, 10.0, a.p.r(22.0)).width(Length::Fill)));"
- [x] The segmented choices as the boards draw them (a glass track, the picked one a light pill), wrapping when narrow — hosts/hearth-ui/apps/forge/src/k.rs: "container(r.wrap()).padding(3.0).style(move |_: &Theme| track(&p2)).into()"
- [x] "Send it to" rows: the name bold, what it makes after it, › — hosts/hearth-ui/apps/forge/src/k.rs: "pub fn target<'a>(p: &Pal, name: &str, what: &str, m: Msg) -> E<'a>"
- [x] Pages come into place with the shared motion (OutCubic, Reduce motion: at once) — hosts/hearth-ui/apps/forge/src/glass.rs: "hearth_ui::motion::rise(body, a.motion.get(\"page\", 1.0))"
- [x] Keys: Tab / Shift+Tab and the arrows go through every control, Enter or Space uses it, Esc closes what's open, Page Up / Page Down the kind tabs; the focus ring always shows on the one in use (shared: hearth_ui::keynav) — hosts/hearth-ui/apps/forge/src/main.rs: "Named::Tab if modifiers.shift() => Some(Msg::Key(Nav::Prev)),"
- [x] The focus ring (the accent, laid over the control without moving it) — hosts/hearth-ui/src/ui.rs: "pub fn focus_ring<'a, M: 'a>(accent: Color, r: f32, inner: Element<'a, M>) -> Element<'a, M>"
- [x] A control that can't work now is no stop: the keys never land on a dead one — hosts/hearth-ui/src/keynav.rs: "let Some(m) = press else { return el };"
- [x] The focus kept in sight: its panel scrolls to it — hosts/hearth-ui/apps/forge/src/main.rs: "return iced::widget::operation::snap_to(g, iced::widget::operation::RelativeOffset { x: None, y: Some(f) });"
- [x] Controller: D-pad through the controls, A uses one, B closes, LB / RB the kind tabs, X turns the model, Y the next page; read by Forge itself only while it's in front (shared: hearth_ui::pad) — hosts/hearth-ui/apps/forge/src/main.rs: "B::Lb => Nav::TabPrev,"
- [x] Desktop Mode's controller helper stands aside while Forge is in front (no pointer or keys twice) — hosts/hearth-ui/src/pad.rs: "pub fn claim(app_id: &str)"
- [x] Touch: a finger turns the model as the mouse does; every button, tab and row works by touch — hosts/hearth-ui/apps/forge/src/view3d.rs: "canvas::Event::Touch(iced::touch::Event::FingerPressed { position, .. }) if b.contains(*position) =>"
- [x] The mouse or touch hides the focus ring until the keys are used again — hosts/hearth-ui/apps/forge/src/main.rs: "Msg::Pointer => a.focus = None,"
- [x] Fits every screen: smallest 640 × 400 points (a handheld at 200 %), opening through app::window — hosts/hearth-ui/apps/forge/src/main.rs: "app::window(\"hearth-forge\", (1840.0, 970.0), (640.0, 400.0))"
- [x] A narrow window (a handheld at 200 %) shows one part at a time with tabs: Make it · The model · Details (the cards under the model) · Send it to; the PC's state in the top bar; the kind tabs on one line that scrolls — hosts/hearth-ui/apps/forge/src/glass.rs: "pub fn three_names(left: &'static str, right: &'static str) -> Vec<&'static str>"
- [x] Drawn by the CPU (no graphics card), the model sits between the view bar and the cards, the glass never over it; no shadows there — hosts/hearth-ui/apps/forge/src/glass.rs: "pub fn split_stage<'a>(stage: E<'a>) -> (Option<E<'a>>, Option<E<'a>>)"
- [x] Side panels a little narrower on a smaller window (a laptop at 150 %) — hosts/hearth-ui/apps/forge/src/glass.rs: "pub fn side_w(a: &App, w: f32) -> f32"
- [x] Pictures of every page at 100 % and 150 %, Glass off, Reduce see-through, light, a handheld, the focus ring, the graphics card — .github/scripts/hearth-apps-rust-shots.d/forge.sh: "fg_page \"$tag-01-make\""
- [x] Forge in the scale test (no window bigger than the screen at 150 % and 200 %) — .github/scripts/hearth-apps-rust-shots.d/zz-scale.sh: "scale_one \"$s-forge\" hearth-forge \"$BIN/hearth-forge-app\""
- [x] US measurements (the owner's): Real size 1 ft tall, sizes in inches, walls in inches, speeds in mph — hosts/hearth-ui/apps/forge/src/forge.rs: "assert!((real_size_m(\"1 ft tall\") - 0.3048).abs() < 1e-9);"

## The finished model in the viewport (the owner's report, Dec 20: "dots" instead of the finished figure)

- [x] Once a model is made, model.glb itself shows: every face, its UVs and its colour, normal, metal and roughness maps (and vertex colours), drawn on the graphics card (needs testing on a device) — hosts/hearth-ui/apps/forge/src/full.rs: "pub fn load(bytes: &[u8], key: u64) -> Result<Full, String>"
- [x] Drawn from the viewport's own camera (turn, zoom, pan, perspective), lit by the light picked; Real, Clay and Shape — hosts/hearth-ui/apps/forge/src/full.wgsl: "fn turn(p: vec3f) -> vec3f"
- [x] The 14 000-face preview only while it loads or is still being made, and as the fallback with why in plain words — hosts/hearth-ui/apps/forge/src/full.rs: "pub fn shows(gpu: bool, done: bool, loaded: bool, failed: Option<&str>, view: &str) -> Shows"
- [x] "Loading the finished model with its textures…" while it loads — hosts/hearth-ui/apps/forge/src/main.rs: "\"Loading the finished model with its textures…\""
- [x] Open in viewer: the system's glTF viewer, else Hearth 3D, else what to get — hosts/hearth-ui/apps/forge/src/main.rs: "k::chip(&p, \"Open in viewer\", false, Sz::Sm, has.then_some(Msg::OpenViewer))"
- [x] Smooth with 740 000 faces: put on the graphics card once, drawn only when the window is; 4K maps halved for the viewport (the file never changed); no CPU at rest — hosts/hearth-ui/apps/forge/src/full.rs: "if pipe.gpu.as_ref().map(|g| g.key) != Some(self.full.key) {"
- [x] Test (red flag 23): a textured model shows its texture, not one colour a face — hosts/hearth-ui/apps/forge/src/full.rs: "fn a_textured_model_shows_its_texture_not_one_colour_a_face()"
- [x] A graphics card that refuses the shader: the preview stays and says so (the shader checked first) — hosts/hearth-ui/apps/forge/src/full.rs: "pub fn check_shader() -> Option<String>"
- [x] The pictures' lantern has a real colour map, pictured on the graphics card — .github/scripts/hearth-apps-rust-shots.d/forge-fixture.py: "write_glb(os.path.join(d, 'model.glb'), lantern(), texture=True)"

## 01 Make a model

- [x] Left panel: Make a model; Photo · Words · Several photos · Words → picture — hosts/hearth-ui/apps/forge/src/main.rs: "let modes = [(\"photo\", \"Photo\"), (\"words\", \"Words\"), (\"photos\", \"Several photos\"), (\"picture\", \"Words → picture\")];"
- [x] The photo well: the photo, its name, Background taken out by itself, Drop a photo · paste · Take one — hosts/hearth-ui/apps/forge/src/main.rs: "k::link(&p, \"Take one\", 12.0, Msg::TakeOne)"
- [x] TELL IT MORE (OPTIONAL) and its words box — hosts/hearth-ui/apps/forge/src/main.rs: "\"Tell it more (optional)\""
- [x] MODEL: the picker ▾ (Hunyuan3D 2.0 · shape and real textures · low-memory), Fits your 12 GB…, All 22 models › — hosts/hearth-ui/apps/forge/src/main.rs: "k::link(&p, format!(\"All {} models ›\", a.cat.models.len()), 11.0, Msg::Page(\"models\"))"
- [x] HOW REAL: Detail Draft / Good / High / Highest — hosts/hearth-ui/apps/forge/src/main.rs: "(\"draft\", \"Draft\"), (\"good\", \"Good\"), (\"high\", \"High\"), (\"highest\", \"Highest\")"
- [x] Textures None / Colour / Real (PBR); Texture size 1K / 2K / 4K — hosts/hearth-ui/apps/forge/src/main.rs: "(\"none\", \"None\"), (\"colour\", \"Colour\"), (\"pbr\", \"Real (PBR)\")"
- [x] Real size 1 ft tall; Same result again 71 204 ↻ — hosts/hearth-ui/apps/forge/src/main.rs: "w::kv(&p, \"Same result again\""
- [x] ✦ Make the model pinned at the panel's foot; On the Nvidia PC · nothing leaves your network · free — hosts/hearth-ui/apps/forge/src/main.rs: "k::wide(&p, \"✦ Make the model\", can.then_some(Msg::Make))"
- [x] Or online with Tripo3D (your key) · 2,275 credits · this one 30 (asked first) — hosts/hearth-ui/apps/forge/src/main.rs: "t(\"Or online with Tripo3D (your key)\", 12.0, p.text)"
- [x] View bar: Shape · Clay · Real · Wire · Textures (Splat for a splat) — hosts/hearth-ui/apps/forge/src/main.rs: "let mut looks = vec![(\"shape\", \"Shape\"), (\"clay\", \"Clay\"), (\"real\", \"Real\"), (\"wire\", \"Wire\"), (\"textures\", \"Textures\")];"
- [x] View bar: ↻ Turn it · Light: workshop ▾ · Floor · Make again · Change it with words… — hosts/hearth-ui/apps/forge/src/main.rs: "k::chip(&p, \"Floor\", false, Sz::Sm, Some(Msg::Set(\"floor\", json!(!floor))))"
- [x] Drag to turn it · scroll to zoom · right-drag to move — hosts/hearth-ui/apps/forge/src/main.rs: "glass::note(a, \"Drag to turn it · scroll to zoom · right-drag to move\")"
- [x] The model's card: its name, 48,210 faces · 24,120 points, Real materials…, 11.8 × 6.9 × 6.9 in · closed (prints solid), Made in 3 min 12 s · Hunyuan3D 2.0 — hosts/hearth-ui/apps/forge/src/main.rs: "format!(\"{:.1} × {:.1} × {:.1} in · {}\""
- [x] DONE Shape 0:48 · textures 2:24 (Making with its step, Stopped with why and Make again) — hosts/hearth-ui/apps/forge/src/main.rs: "parts.push(format!(\"Shape {}\", forge::mmss(x)));"
- [x] Compare with your photo switch — hosts/hearth-ui/apps/forge/src/main.rs: "t(\"Compare with your photo\", 12.0, p.text)"
- [x] ITS MATERIALS (PBR): Colour, Roughness, Metal, Bumps — hosts/hearth-ui/apps/forge/src/main.rs: "(\"map-bumps.png\", \"Bumps\", (\"#8080ff\", \"#6070f0\"))"
- [x] READY IT FOR: For a game Phone 5K / Laptop 15K / PC 50K / Keep all — hosts/hearth-ui/apps/forge/src/main.rs: "(\"phone\", \"Phone 5K\"), (\"laptop\", \"Laptop 15K\"), (\"pc\", \"PC 50K\"), (\"all\", \"Keep all\")"
- [x] Textures for a small laptop 1024 px / 2048 px / Keep; For printing Make it solid · Flat bottom · Hollow, 0.08 in walls — hosts/hearth-ui/apps/forge/src/main.rs: "togp(a, \"hollow\", \"Hollow, 0.08 in walls\")"
- [x] Right panel: Send it to Hearth 3D · Godot · Gravesleep · Noclip Protocol (O3DE) · Hearth CAD · Anycubic Chiron · Anime finish · Save as… — hosts/hearth-ui/apps/forge/src/main.rs: "k::target(&p, \"Anime finish\", \"flat colours, ink lines\", Msg::Send(\"anime\"))"
- [x] WAITING: Knight's helmet, dented · from words next; Backrooms chair, 3 photos 2nd — hosts/hearth-ui/apps/forge/src/main.rs: "t(ordinal(i), 12.0, p.muted)"
- [x] MADE LATELY: the six as pictures with their names, two across — hosts/hearth-ui/apps/forge/src/main.rs: "for pair in done.chunks(2) {"
- [x] Every model kept in ~/Hearth/Forge with its photo, words and settings · Edit layout — hosts/hearth-ui/apps/forge/src/main.rs: "k::link(&p, \"Edit layout\", 12.0, Msg::Describe(hearth_ui::arrange::edit_layout()))"
- [x] Credit: built on Hunyuan3D, TRELLIS, TripoSR and the other open models (each model's own licence) · in the Hearth Store — hosts/hearth-ui/apps/forge/src/main.rs: "\" · in the Hearth Store\""

## 02 Characters

- [x] Characters: Type it (AI) · Random + sliders · Both — hosts/hearth-ui/apps/forge/src/gen.rs: "[(\"ai\", \"Type it (AI)\"), (\"roll\", \"Random + sliders\"), (\"both\", \"Both\")]"
- [x] Characters: A calm adult elf swordswoman with long silver hair… — hosts/hearth-ui/apps/forge/src/gen.rs: "A calm adult elf swordswoman with long silver hair…"
- [x] Characters: ⚄ Roll 6 and ✦ Make the character pinned at the panel's foot; Roll: from parts… ; If the PC is off: Tripo3D (your key) · this one N credits, asked first — hosts/hearth-ui/apps/forge/src/gen.rs: "foot = Some(go(a, \"the character\"));"
- [x] Characters: Kind Human · Elf · Beastkin · Demon · Dragonkin · Any — hosts/hearth-ui/apps/forge/src/gen.rs: "c = c.push(cap(&p, \"Kind\")).push(seg_of(&p, &strs(k, \"characterKinds\"), &s(&v, \"kind\"), \"kind\"));"
- [x] Characters: Lock what you like · roll the rest: Hair, Outfit, Face, Extras, each with its lock and ▾ — hosts/hearth-ui/apps/forge/src/gen.rs: ".push(piece(a, &v, \"extras\", \"Extras\""
- [x] Characters: BODY Height 5 ft 7 in, Build, Bust, Hips; HOW WILD Variety, each slider with its lock (Left / Right move a slider by the keys) — hosts/hearth-ui/apps/forge/src/gen.rs: "Msg::Gen(GMsg::Set(k, json!(((x + 0.05).min(1.0) * 100.0).round() / 100.0))),"
- [x] Characters: Always an adult · always clothed — hosts/hearth-ui/apps/forge/src/gen.rs: "\"Always an adult · always clothed\""
- [x] Characters: View bar: Real · Clay · Wire · Textures · Whole body / Face · ↻ Turn it · Light: stage ▾ · Make again · Change it with words… — hosts/hearth-ui/apps/forge/src/gen.rs: "\"Whole body / Face\""
- [x] Characters: Physics switch; READY / state line — hosts/hearth-ui/apps/forge/src/gen.rs: "t(\"Physics\", 12.0, p.muted)"
- [x] Characters: MADE FROM and NAME AND STORY (OPTIONAL): Name ↻ · Kind · Class ▾ · Voice ▾ · its story ↻ — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Name and story (optional)\")"
- [x] Characters: Send it to "Character creator · keep editing" — hosts/hearth-ui/apps/forge/src/gen.rs: "\"Character creator · keep editing\""
- [x] Characters: ROLLED · Pick one, lock what you like, roll again. — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] Characters: MADE LATELY: the rolled ones as pictures with their names, two across (pick one) — hosts/hearth-ui/apps/forge/src/gen.rs: "if i > 0 && i % 2 == 0 {"
- [x] Characters: Every character kept in ~/Hearth/Forge/characters with its words, locks and settings ·  · Edit layout — hosts/hearth-ui/apps/forge/src/gen.rs: "Every character kept in ~/Hearth/Forge/characters with its words, locks and settings · "

## 03 Clothing

- [x] Clothing: Type it (AI) · Random + sliders · Both — hosts/hearth-ui/apps/forge/src/gen.rs: "[(\"ai\", \"Type it (AI)\"), (\"roll\", \"Random + sliders\"), (\"both\", \"Both\")]"
- [x] Clothing: Gothic striped corset dress with black lace trim… — hosts/hearth-ui/apps/forge/src/gen.rs: "Gothic striped corset dress with black lace trim…"
- [x] Clothing: ⚄ Roll 6 and ✦ Make the outfit pinned at the panel's foot; Roll: from parts… ; If the PC is off: Tripo3D (your key) · this one N credits, asked first — hosts/hearth-ui/apps/forge/src/gen.rs: "foot = Some(go(a, \"the outfit\"));"
- [x] Clothing: An outfit is made and worn whole: Top, Bottom, Legs, Feet, Neck, Head, each with its lock — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"An outfit is made and worn whole\")"
- [x] Clothing: Style · Material · Pattern and colours (the three swatches) · Frills, Skirt length, Wear — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Pattern and colours\")"
- [x] Clothing: View bar: On: the base ▾; Try it on everyone switch — hosts/hearth-ui/apps/forge/src/gen.rs: "t(\"Try it on everyone\", 12.0, p.muted)"
- [x] Clothing: ITS MATERIALS (PBR) and FIT CHECK — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Fit check\")"
- [x] Clothing: Send it to "Pack: my clothing (a mod others can use) — hosts/hearth-ui/apps/forge/src/gen.rs: "\"Pack: my clothing (a mod others can use)"
- [x] Clothing: ROLLED · Pick one, lock what you like, roll again. — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] Clothing: MADE LATELY: the rolled ones as pictures with their names, two across (pick one) — hosts/hearth-ui/apps/forge/src/gen.rs: "if i > 0 && i % 2 == 0 {"
- [x] Clothing: Every outfit kept in ~/Hearth/Forge/clothing and shows up in the creator's Outfit tab ·  · Edit layout — hosts/hearth-ui/apps/forge/src/gen.rs: "Every outfit kept in ~/Hearth/Forge/clothing and shows up in the creator's Outfit tab · "

## 04 Weapons & items

- [x] Weapons & items: Type it (AI) · Random + sliders · Both — hosts/hearth-ui/apps/forge/src/gen.rs: "[(\"ai\", \"Type it (AI)\"), (\"roll\", \"Random + sliders\"), (\"both\", \"Both\")]"
- [x] Weapons & items: Or just say it: a cursed black axe with a screaming skull — hosts/hearth-ui/apps/forge/src/gen.rs: "Or just say it: a cursed black axe with a screaming skull"
- [x] Weapons & items: ⚄ Roll 6 and ✦ Make the weapon pinned at the panel's foot; Roll: from parts… ; If the PC is off: Tripo3D (your key) · this one N credits, asked first — hosts/hearth-ui/apps/forge/src/gen.rs: "foot = Some(go(a, \"the weapon\"));"
- [x] Weapons & items: Weapon Sword … Staff · More ▾; Item Potion … Food — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Weapon\")).push(wc).push(cap(&p, \"Item\"))"
- [x] Weapons & items: Shape: Length 2 ft 11 in, Blade width 2.0 in, Curve, Guard, Grip; Made of ▾; Rarity; Element; Engraving; Gems — hosts/hearth-ui/apps/forge/src/gen.rs: ".push(cap(&p, \"Rarity\"))"
- [x] Weapons & items: View bar: In a hand: nobody ▾; Show the glow switch — hosts/hearth-ui/apps/forge/src/gen.rs: "t(\"Show the glow\", 12.0, p.muted)"
- [x] Weapons & items: IN THE GAME (Attack, Speed, damage, Skill ↻) and WHERE IT SHOWS UP (Drops from, Shop, Price, Description ↻) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Where it shows up\")"
- [x] Weapons & items: Send it to "Anime game · your hero's hand" — hosts/hearth-ui/apps/forge/src/gen.rs: "\"Anime game · your hero's hand\""
- [x] Weapons & items: ROLLED · Rolling makes the shape… — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] Weapons & items: MADE LATELY: the rolled ones as pictures with their names, two across (pick one) — hosts/hearth-ui/apps/forge/src/gen.rs: "if i > 0 && i % 2 == 0 {"
- [x] Weapons & items: Every weapon and item kept in ~/Hearth/Forge/weapons and ~/Hearth/Forge/items ·  · Edit layout — hosts/hearth-ui/apps/forge/src/gen.rs: "Every weapon and item kept in ~/Hearth/Forge/weapons and ~/Hearth/Forge/items · "

## 05 Monsters

- [x] Monsters: Type it (AI) · Random + sliders · Both — hosts/hearth-ui/apps/forge/src/gen.rs: "[(\"ai\", \"Type it (AI)\"), (\"roll\", \"Random + sliders\"), (\"both\", \"Both\")]"
- [x] Monsters: A labyrinth spider monster, black chitin with red markings… — hosts/hearth-ui/apps/forge/src/gen.rs: "A labyrinth spider monster, black chitin with red markings…"
- [x] Monsters: ⚄ Roll 6 and ✦ Make the monster pinned at the panel's foot; Roll: from parts… ; If the PC is off: Tripo3D (your key) · this one N credits, asked first — hosts/hearth-ui/apps/forge/src/gen.rs: "foot = Some(go(a, \"the monster\"));"
- [x] Monsters: Body 2 legs … Flying; Kind ▾ (24 kinds); Parts; Skin; Size 7 ft across; Scary; Rank F … SS — hosts/hearth-ui/apps/forge/src/gen.rs: ".push(cap(&p, \"Rank\"))"
- [x] Monsters: View bar: ▶ Walk; Idle / Walk / Attack / Hit / Die — hosts/hearth-ui/apps/forge/src/gen.rs: "for mv in [\"Idle\", \"Walk\", \"Run\", \"Attack\", \"Hit\", \"Die\"] {"
- [x] Monsters: IN THE GAME (Level and health, Attacks, Weak to, Lives on) and DROPS (made in Weapons & items ›, XP, gold) — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Drops\")"
- [x] Monsters: Send it to "Anime game · reborn as (play as it)" — hosts/hearth-ui/apps/forge/src/gen.rs: "\"Anime game · reborn as (play as it)\""
- [x] Monsters: ROLLED · Pick one, lock what you like, roll again. — hosts/hearth-ui/apps/forge/src/gen.rs: "cap(&p, \"Rolled\")"
- [x] Monsters: MADE LATELY: the rolled ones as pictures with their names, two across (pick one) — hosts/hearth-ui/apps/forge/src/gen.rs: "if i > 0 && i % 2 == 0 {"
- [x] Monsters: Every monster kept in ~/Hearth/Forge/monsters with its rig, moves and numbers ·  · Edit layout — hosts/hearth-ui/apps/forge/src/gen.rs: "Every monster kept in ~/Hearth/Forge/monsters with its rig, moves and numbers · "

### Added on 05 Monsters at the owner's request (Dec 21, 2026: the parts monsters look "super low quality and fake like toys"; "Yes do it for the monsters")

Not on the board: these rows are added to it, nothing of the board is taken away. CI pictures: forge-glass-100-05-monsters, forge-glass-150-05-monsters, forge-glass-100/150-24-monsters-making, forge-glass-100/150-25-monsters-failed.

- [x] Monsters: Made with: AI (Hunyuan3D 2.1 or TRELLIS.2) · Quick sketch (the parts generator), under how you make it — hosts/hearth-ui/apps/forge/src/gen.rs: "(\"Quick sketch\".to_string(), mk == \"sketch\""
- [x] Monsters: Element (None, Fire, Ice, Lightning, Dark, Holy) with its lock, after Rank; it goes into the prompt — hosts/hearth-ui/apps/forge/src/gen.rs: "lock(&p, &v, \"element\")"
- [x] Monsters: the line under Roll 6 and Make says how they're made (AI: six made on the Nvidia PC one after another; Quick sketch: from parts here) — hosts/hearth-ui/apps/forge/src/gen.rs: "Roll: six made by AI on the Nvidia PC, one after another · Make: this one · free"
- [x] Monsters: Roll 6 asks the Nvidia PC for six (the locks kept), each made start to end in its queue: concept picture, shape, textures (PBR), rig, moves — hosts/hearth-ui/apps/forge/helper/hearth-forge.py: "def run_monster(d):"
- [x] Monsters: MAKING · Monster 2 of 6 · Concept picture ✓ · Shape ✓ · Textures (PBR) … · Rig · Moves · about N min left · N more after it (live from the PC; WAITING while you play) — hosts/hearth-ui/apps/forge/src/gen.rs: "fn monster_queue_line(a: &App) -> Option<(String, String)> {"
- [x] Monsters: when the Nvidia PC is off, busy or can't make it: why in plain words, Try again, Quick sketch now (and Tripo3D for one, Keep waiting while it plays) — hosts/hearth-ui/apps/forge/src/gen.rs: "if fb.roll { \"Quick sketch 6 now\" } else { \"Quick sketch now\" }"
- [x] Monsters: an AI monster shown as its real textured model.glb in the viewport (PR #32's viewer), its moves played on its rig — hosts/hearth-ui/apps/forge/src/gen.rs: "let prog = crate::full::Program { full: f, cam: a.cam, look: if view == \"clay\" { 1 } else { 0 }"
- [x] Monsters: Open in viewer beside ▶ Walk for an AI monster — hosts/hearth-ui/apps/forge/src/gen.rs: "crate::k::chip(&p, \"Open in viewer\", false, Sz::Sm, glb.then_some(Msg::Gen(GMsg::OpenViewer)))"
- [x] Monsters: DONE · Picture · shape · textures · rig · moves, each with its time, for an AI one — hosts/hearth-ui/apps/forge/src/gen.rs: "[(\"picture\", \"Picture\"), (\"shape\", \"shape\")"
- [x] Monsters: its card: rank · body · size; faces · real textures (PBR) · rigged with its moves; Made by AI: the model · rigged by the rigger — hosts/hearth-ui/apps/forge/helper/forge_gen.py: "card['line3'] = 'Made by AI: %s · rigged by %s'"
- [x] Settings: Monsters made by AI: Made with Hunyuan3D 2.1 · TRELLIS.2; Rigged by UniRig · Puppeteer; whether the Nvidia PC has each (checked live) — hosts/hearth-ui/apps/forge/src/models.rs: "tb(\"Monsters made by AI\", 14.0, p.text)"

## 06 Models (All models)

- [x] Side list: Make a model · Models 22 · Made 6 · Waiting 2 · Settings — hosts/hearth-ui/apps/forge/src/models.rs: "nav(&p, \"Settings\", String::new(), pg == \"settings\", Msg::Page(\"settings\")),"
- [x] SHOW: Every model · Fit my 12 GB · Installed · Real materials (PBR) · Free for paid work, each with its count — hosts/hearth-ui/apps/forge/src/models.rs: "nav(&p, \"Free for paid work\""
- [x] ONLINE (YOUR KEY): the Tripo3D card with Use it, pinned at the side's foot — hosts/hearth-ui/apps/forge/src/models.rs: "Some(column![ps.take(\"online\"), ps.take(\"kept\")].into())"
- [x] Models are kept in ~/Hearth/Forge/models · 12 GB used · 43 GB free — hosts/hearth-ui/apps/forge/src/models.rs: "format!(\"Models are kept in ~/Hearth/Forge/models · {} used · {} free\""
- [x] One big glass panel: Every model Hearth Forge can use; ⌕ Find a model; Sort: Fits first ▾; Get the best 4 for my PC — hosts/hearth-ui/apps/forge/src/models.rs: "crate::k::input(w::input(&p, \"⌕ Find a model\", &a.search, 13.0, Msg::Search).padding(8.0), \"forge-search\")"
- [x] Each runs on your Nvidia PC. "Fits" is for your RTX 5070's 12 GB… — hosts/hearth-ui/apps/forge/src/models.rs: "Each runs on your Nvidia PC. \\\"Fits\\\" is for your {}'s {} GB"
- [x] The table: Model · maker, Makes, Memory it needs, On your 12 GB (its tag), Licence, Get; grouped as the board — hosts/hearth-ui/apps/forge/src/models.rs: "for (i, h) in [\"Model\", \"Makes\", \"Memory it needs\", &format!(\"On your {vram} GB\"), \"Licence\"].iter().enumerate() {"
- [x] Credit: each model credited with its own licence · numbers are each maker's own — hosts/hearth-ui/apps/forge/src/models.rs: "\" · numbers are each maker's own\""

## 07 Rig

- [x] Rig a model; MODEL ▾; Or drop a .glb .fbx .obj from anywhere — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Or drop a .glb .fbx .obj from anywhere\""
- [x] WHAT IT IS (FORGE LOOKED FOR ITSELF) in a glass well — hosts/hearth-ui/apps/forge/src/rig.rs: "cap(&p, \"What it is (Forge looked for itself)\")"
- [x] RIG WITH UniRig · Puppeteer · Both, keep the better; the licence line; Get UniRig (its own files, checked) — hosts/hearth-ui/apps/forge/src/rig.rs: "\"UniRig · any shape · 8 GB · MIT · Puppeteer · Apache 2.0\""
- [x] HOW IT BENDS: Bones, Skin, Left and right, For — hosts/hearth-ui/apps/forge/src/rig.rs: "w::kv(&p, \"Left and right\""
- [x] ✦ Rig it pinned at the foot; About 40 s on the Nvidia PC…; THEN Animate it · walk, run, idle, turn › — hosts/hearth-ui/apps/forge/src/rig.rs: "Some(column![go, ui::gap(1.0, 10.0), then].into())"
- [x] View bar: Model · Model + bones · Bones · Skin weights; ↻ Turn it · Try a pose · Add a bone · Move a joint · Paint weights · Undo — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Paint weights\", a.rg.tool == Tool::Paint"
- [x] Drag to turn it · click a joint to move it · Try a pose bends it to check the skin — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Drag to turn it · click a joint to move it · Try a pose bends it to check the skin\""
- [x] RIGGED · 54 BONES; ● root ● feet on the floor — bones; Bend test switch — hosts/hearth-ui/apps/forge/src/rig.rs: "w::tag(&p, format!(\"Rigged · {} bones\", n(rj, \"bones\")), Tg::Ok)"
- [x] LEGS · PICK ONE TO CHECK ITS SKIN (Left leg, Right leg…) and SKIN WEIGHTS · THE PICKED JOINT (Paint weights or Smooth this leg) in the glass panel under it — hosts/hearth-ui/apps/forge/src/rig.rs: "let below: E<'a> = row![legs_card, weights].spacing(10.0).height(Length::Fixed(140.0)).into();"
- [x] Skeleton: NAMES Bone names Plain · Mixamo · Unreal (and its tree) — hosts/hearth-ui/apps/forge/src/rig.rs: "(\"plain\", \"Plain\".into()), (\"mixamo\", \"Mixamo\".into()), (\"unreal\", \"Unreal\".into())"
- [x] SEND IT TO Noclip Protocol (O3DE) .fbx rigged · Godot · Gravesleep .glb rigged · Hearth 3D · Save as… .glb .fbx — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Noclip Protocol (O3DE) · .fbx rigged\""
- [x] RIGGED LATELY as pictures with their names; Your rigged models › — hosts/hearth-ui/apps/forge/src/rig.rs: "r = r.push(container(crate::lately_tile(a, it)).width(Length::FillPortion(1)));"
- [x] Credit: Rig it: UniRig (MIT) and Puppeteer (Apache 2.0) on your PC · 2 legs, 10 legs, no legs, wings: whatever you make — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Rig it: UniRig (MIT) and Puppeteer (Apache 2.0) on your PC\""

## 08 Animate

- [x] Animate it; Elf ranger · rigged — hosts/hearth-ui/apps/forge/src/rig.rs: "w::h2(&p, \"Animate it\")"
- [x] ITS MOVES: Idle loop · 3 s, Walk, Run, Turn left…, each plays when picked — hosts/hearth-ui/apps/forge/src/rig.rs: "list = list.push(match msg { Some(m) => crate::k::click(r, m, p.r(8.0)), None => r.into() });"
- [x] + Walk-type move · + From words · + From a video — hosts/hearth-ui/apps/forge/src/rig.rs: "\"+ From a video\""
- [x] MAKE A MOVE FROM WORDS (PUPPETEER + WAN 2.2), its words, ✦ Make this move, About 6 min…, Get Wan 2.2 / Get Puppeteer for moves from words — hosts/hearth-ui/apps/forge/src/rig.rs: "\"✦ Make this move\""
- [x] View bar: Model · Model + bones · Bones; ▶ Play · Speed 1× · Floor: flat ▾ · Follow it · Onion skin — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Onion skin\", a.rg.onion"
- [x] WALK 1.1 s loop; Feet stick to the floor switch — hosts/hearth-ui/apps/forge/src/rig.rs: "format!(\"{secs:.1} s loop · \")"
- [x] WHICH FEET ARE DOWN (GREEN) THROUGH ONE STEP (drag a bar…) and TIMELINE · WALK (0 s … 1.1 s) side by side under it — hosts/hearth-ui/apps/forge/src/rig.rs: "row![t(\"0 s\", 12.0, p.muted), Space::new().width(Length::Fill), t(format!(\"{secs:.1} s\"), 12.0, p.muted)]"
- [x] How it walks: Two legs: steps heel to toe; arms swing against the legs. (the Gait choice for more legs) — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Two legs: steps heel to toe; arms swing against the legs.\""
- [x] Speed 3.1 mph (typed in mph or m/s); Stride · Lift feet · Body · Feel — hosts/hearth-ui/apps/forge/src/rig.rs: "format!(\"{:.1} mph\", ms * 2.236_936)"
- [x] TWO-LEGGED ONES TOO; SEND IT TO .fbx + 4 moves · .glb + moves · Save as… each move named; Moves are named Idle, Walk… — hosts/hearth-ui/apps/forge/src/rig.rs: "\"Moves are named Idle, Walk, Run, Turn left… so games find them\""

## 09 Settings

- [x] Settings in the big glass panel beside the side list — hosts/hearth-ui/apps/forge/src/models.rs: "w::h2(&p, \"Settings\")"
- [x] Where models are made: found by itself on the Hearth network; chris-hearth.hearth · found by itself; Use another PC… — hosts/hearth-ui/apps/forge/src/models.rs: "crate::k::chip(&p, \"Use another PC…\", false, Sz::Sm, Some(Msg::EditServer))"
- [x] On this PC: on (it starts a minute after you sign in, and waits while you play) · Turn it off — hosts/hearth-ui/apps/forge/src/models.rs: "crate::k::chip(&p, \"Turn it off\", false, Sz::Sm, Some(Msg::TurnOff))"
- [x] Your Tripo3D key and Your Hugging Face key side by side: Paste it here · Keep it — hosts/hearth-ui/apps/forge/src/models.rs: "if k == \"tripo3d\" { \"forge-key-tripo\" } else { \"forge-key-hf\" }"
- [x] Gravesleep's Godot project and Noclip Protocol's O3DE project side by side — hosts/hearth-ui/apps/forge/src/models.rs: "if k == \"godotProject\" { \"forge-folder-godot\" } else { \"forge-folder-o3de\" }"
- [x] Blender is here: saving .obj .fbx .stl .usdz, fewer faces and printing work. — hosts/hearth-ui/apps/forge/src/models.rs: "\"Blender is here: saving .obj .fbx .stl .usdz, fewer faces and printing work.\""

## Every part of today's Forge kept (hearth-workspace hearth/mockups/2026-12-20-forge-facelift/PARTS.md)

- [x] Made, Waiting and Your rigged models pages in the same glass — hosts/hearth-ui/apps/forge/src/rig.rs: "crate::glass::shield(crate::glass::panel(a, scrollable(container(body)"
- [x] Setting up Hearth Forge on this PC / its address when it isn't reachable — hosts/hearth-ui/apps/forge/src/main.rs: "k::chip(&p, \"Set up Hearth Forge on this PC\", true, Sz::Sm, Some(Msg::SetUp))"
- [x] Describe it, Edit layout and drag and drop (Studio) keep working on every page — hosts/hearth-ui/apps/forge/src/main.rs: "hearth_ui::arrange::parts(\n        &a.describe,\n        &p,\n        \"make\","
