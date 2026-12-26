# The installer (the approved page, ui/installer.html), drawn in Rust for Hearth from scratch

Mockups: installer/installer-page.jpg
Release: later

The picture is the approved page itself, photographed screen by screen. The from-scratch system's stick has no web page engine,
so the same page is drawn by `os-bases/scratch/install/app`. The run "Hearth from scratch, the installer's screens" puts each
screen beside the page at 1280x800, 1366x768, 1920x1080 and 1920x1080 at 150 % (draft release hearth-scratch-pictures,
hearth-scratch-installer-*). "The installer used" goes through all of it with a keyboard, a controller, a finger and a mouse, each alone.

What is different on purpose, and why:
- Added: only a drive's free space can be used (the page takes the whole drive), a keyboard layout to pick, and its line on the last look.
- "First start" says Your desktop or Your sign-in screen, and the last page says to sign in to Steam in Hearth OS: this system doesn't start in Steam Game Mode by itself yet.
- Added, so a mouse alone is enough: the keyboard button in the Wi-Fi password box, a click on "F2 Keyboard" at the bottom, "Press and hold" on the
  button that erases, and an ordinary wheel through the drives. "Look again" when every drive is too small. A finger isn't told about keys.
- "Turn off" on the last page says Hearth OS is installed.

## Everywhere
- [x] The real flame, its gradient and its soft glow — os-bases/scratch/install/app/src/draw.rs: "pub fn flame<"
- [x] The opening picture with the mark and HEARTH OS — os-bases/scratch/install/app/src/pages.rs: "fn splash<"
- [x] The bar at the top: flame, Hearth OS, Install, and the five steps — os-bases/scratch/install/app/src/pages.rs: "fn top<"
- [x] The hints at the bottom, for the controller, the keyboard or a finger, whichever was used last — os-bases/scratch/install/app/src/pages.rs: "fn hints<"
- [x] Messages that come up and go away — os-bases/scratch/install/app/src/main.rs: "fn toast("
- [x] The page's own keyboard on the screen: capitals, symbols, delete, space, Done — os-bases/scratch/install/app/src/pages.rs: "fn keyboard<"
- [x] Moving goes to the nearest control that way — os-bases/scratch/install/app/src/stops.rs: "pub fn next("
- [x] Follows Reduce motion — os-bases/scratch/install/app/src/main.rs: "hearth_ui::motion::reduced()"
- [x] The page's two small sounds (moving, choosing), as quiet as the page has them; heard coming out of a virtual PC's sound card in "The installer used" — os-bases/scratch/install/app/src/sound.rs: "pub fn play("
- [x] The control with the focus grows by 3 to 4 % — os-bases/scratch/install/app/src/stops.rs: "pub fn grows<"
- [x] The big titles' letters sit a little closer together — os-bases/scratch/install/app/src/tight.rs: "pub fn title<"

## Welcome
- [x] Title, words and Let's go — os-bases/scratch/install/app/src/pages.rs: "ready to play."
- [x] Controllers: looking for more, connected, pairing, failed with Try again, and how to pair each kind — os-bases/scratch/install/app/src/pages.rs: "fn pads<"
- [x] A Bluetooth controller in pairing mode is paired by itself — os-bases/scratch/install/app/src/bt.rs: "pub fn start("
- [x] The language button — os-bases/scratch/install/app/src/pages.rs: "English (US)"
- [x] The button that turns the picture, a quarter at a time — os-bases/scratch/install/app/src/pc.rs: "pub fn rotate("
- [x] Turn off, which asks first — os-bases/scratch/install/app/src/main.rs: "Box_::TurnOff"
- [x] The look button with its three colors, and Dark or Light — os-bases/scratch/install/app/src/pages.rs: "Look: {look}"
- [x] Pick a look: eight tiles, each with its own small picture, and Dark, Light, Auto — os-bases/scratch/install/app/src/draw.rs: "pub fn preview<"
- [x] Gaming's cut corners, Synthwave's floor and lines, Cabin's wood, Glass's lights — os-bases/scratch/install/app/src/draw.rs: "impl Paint for Backdrop"

## Internet
- [x] Networks with their strength and lock, connected, look again, cable, no Wi-Fi, Wi-Fi off — os-bases/scratch/install/app/src/pages.rs: "fn internet<"
- [x] The password box — os-bases/scratch/install/app/src/pages.rs: "fn modal<"

## Drive
- [x] A card for each drive: name, size, kind, what's on it to scale, too small ones dimmed with why — os-bases/scratch/install/app/src/pages.rs: "fn drive_card<"
- [x] Erase? in red, saying what's on it — os-bases/scratch/install/app/src/pages.rs: "fn confirm<"
- [x] Held for a second and a half to erase, with the bar that fills — os-bases/scratch/install/app/src/pages.rs: "fn hold<"

## You
- [x] Name, user name, PC name, password twice, each with its hint and what's wrong with it — os-bases/scratch/install/app/src/pages.rs: "fn you<"
- [x] No password, and Ask for my password when Hearth OS starts — os-bases/scratch/install/app/src/pages.rs: "sw-ask"
- [x] The time zone, found from the internet, the quick ones, and all of them by region with their time — os-bases/scratch/install/app/src/pages.rs: "fn time<"

## Install
- [x] The last look, line by line — os-bases/scratch/install/app/src/pages.rs: "fn review<"
- [x] The big number, what it's doing, the five steps, the bar at the top and the sparks — os-bases/scratch/install/app/src/pages.rs: "fn install<"
- [x] Hearth OS is ready: take out the stick, Restart now, Turn off — os-bases/scratch/install/app/src/pages.rs: "is ready."
- [x] When it fails: what went wrong, and Try again — os-bases/scratch/install/app/src/pages.rs: "fn failed<"

## Still to see
- [ ] Tried on a real PC, with a real Bluetooth controller and real Wi-Fi
