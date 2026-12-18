# Hearth Cooler Screen: Ithil's room on her face (boards drawn Dec 17, 2026)

The owner, Dec 11: the Ithil face becomes "her Room or whatever room she walks into"; Dec 17: "Needs to be either a
realistic 3d model ect ooorrr a good animie type setup", "Do both", "Want here to look like both of them with a switch to
change it", "The animie version Needs to be like an anime show / video", "She dosnt have to be a 3d model as well".
Then he chose "Finish the parts first" (build every missing board part before the Store send). Sources:
hearth-workspace hearth/mockups/2026-12-17-ithil-room-3d (cabin.py, draw2d.py, make.py). Ithil has no model of her own
yet: the orange look is April's model and drawing, the black look the same recoloured. The pictures on the cooler are
those renders, built into the app (hosts/hearth-ui/apps/cooler-screen/art/ithil, room.rs). Board 5 (six scenes) was
asked for as pictures, not as a part of the app, so it isn't listed here.

Mockups: cooler-screen-ithil/ithil-1-switches.png, cooler-screen-ithil/ithil-2-day-real.png, cooler-screen-ithil/ithil-3-anime-drawn.png, cooler-screen-ithil/ithil-4-page.png
Release: next

## Board 1: two switches
- [x] Her look: orange or black — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "format!(\"real-{}-{}\", c.ithil_look"
- [x] The style: realistic or anime — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "if c.ithil_style == \"anime\""
- [x] Her words in a white bubble at the top right, its tail toward her — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "fn bubble(pm: &mut Pixmap, words: &str)"
- [x] Her words: what Hearth AI leaves for the cooler, else the last thing she said in her own chat — hosts/hearth-ui/apps/cooler-screen/src/data.rs: "pub fn ithil_chat("
- [ ] Drawn live in 3D (now the same cabin's renders, one for each thing she does and each time of day; live drawing needs a 3D renderer in the app)

## Board 2: her day, realistic
- [x] Morning: tea by the window — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "6..=9 => \"tea\""
- [x] A job for you: at her desk (Hearth AI has her on a job) — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "d.ithil_doing.is_some() => \"desk\""
- [x] A picture to make: at the easel (the desk and the easel in turn in the day) — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "[\"desk\", \"paint\"]"
- [x] Evening: reading by the fire — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "17..=21 => \"read\""
- [x] News: she turns and tells you (her words take over the turns while the bubble shows) — hosts/hearth-ui/apps/cooler-screen/src/show.rs: "she turns and tells you"
- [x] Night: asleep in her chair (and when Hearth AI says she's asleep) — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "return \"sleep\";"
- [ ] The camera follows her around the cabin as she goes from one thing to the next (now a cut from one to the next; her walk needs rendered frames)

## Board 3: anime, drawn like a show
- [x] The painted room with her drawing on top, orange and black looks — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "format!(\"anime-{}-{}\", c.ithil_look, moment(d))"
- [x] Morning, day, evening and night — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "17..=20 => \"evening\""
- [x] Her one drawing stands still (each thing she does needs a drawing of its own) — hosts/hearth-ui/apps/cooler-screen/src/room.rs: "No new art"

## Board 4: Faces › Ithil
- [x] Faces › Ithil, her room as it shows now — hosts/hearth-ui/apps/cooler-screen/src/main.rs: "Some(\"ithil\") => (Page::Faces, Some(\"ithil\".to_string()))"
- [x] Her look: Orange | Black, side by side — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "\"Long orange hair and red eyes, or long black hair\""
- [x] Style: Realistic | Anime — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "\"Drawn like real life, or like an anime show\""
- [x] Show her room: she's always there, not just when she has news, a switch — hosts/hearth-ui/apps/cooler-screen/src/show.rs: "\"ithil\" => c.ithil_room || d.ithil.is_some()"
- [x] What she does there › (her day, or one of them) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "\"What she does there\""
- [x] Show what she says › (in a bubble over her room for 15 seconds) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "\"Show what she says\""
- [x] Hearth AI: Running: she's doing "…", with its dot, checked live — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Running: she's doing"
- [x] The note: pauses while a game runs full screen, without Hearth AI she goes by the time of day — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Without Hearth AI she goes by the time of day."
- [x] Both looks, both styles: four small pictures under hers — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "\"Both looks, both styles\""
- [x] Along the bottom: A Select, B Back, X Show on the cooler now, LB RB Previous / next page — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "on every page, as on the boards"
