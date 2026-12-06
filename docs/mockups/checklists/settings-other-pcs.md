# Settings: change your other PCs' settings from any of your PCs (approved Dec 5, 2026)

The owner, Dec 5: "i want to be able to change every one of my devices settings from my anyone of my devices pc",
"Beside it i want to be able to set the settings on my other PCs as well so make some mockups of that", "i also want a
button that updates all the hearth apps", then "i like it". Built in Settings in Rust (hosts/hearth-ui/apps/settings,
pcs.rs), Hearth Link (hosts/hearth-link: remote_settings.rs, apps.rs) and the Hearth Store (update_all.rs). Ships as
Store updates of Settings, Hearth Link and the Hearth Store. Sources: hearth-workspace
hearth/mockups/2026-12-05-settings-other-pcs.

Mockups: settings-other-pcs/settings-1-devices.png, settings-other-pcs/settings-2-other.png, settings-other-pcs/settings-3-pick.png, settings-other-pcs/settings-4-asleep.png, settings-other-pcs/settings-5-family.png, settings-other-pcs/settings-6-saved.png, settings-other-pcs/settings-7-updates.png
Release: next

## Every board
- [x] The PC picker under your name: this PC (its name under it), or the PC being changed in orange ("Changing its settings from here"), ⌄ — hosts/hearth-ui/apps/settings/src/pcs.rs: "Changing its settings from here"
- [x] X on a controller: Pick a PC (in the hints along the bottom) — hosts/hearth-ui/apps/settings/src/frame.rs: "Some(\"Pick a PC\")"
- [x] Every program Settings runs and every file it reads is the picked PC's, through Hearth Link — hosts/hearth-ui/src/run.rs: "pub fn wrap(cmd: &[String], input_env: bool) -> Vec<String>"
- [x] On the other PC: its own home and its own copy of Mantel's helpers — hosts/hearth-link/src/remote_settings.rs: "pub fn resolve(cmd: Vec<String>, home: &str, shell: &str)"

## 1. Your devices
- [x] "Change any of your PCs from here" with how (pick one below, or the PC picker, X) — hosts/hearth-ui/apps/settings/src/pcs.rs: "Change any of your PCs from here"
- [x] "Hearth apps on all your PCs" with Update all Hearth apps (asleep ones woken first) — hosts/hearth-ui/apps/settings/src/pcs.rs: "Hearth apps on all your PCs"
- [x] Your PCs: this PC (you are here), then each PC: On / Asleep, Wake when asleep, Settings — hosts/hearth-ui/apps/settings/src/pcs.rs: "btn(&p, \"Settings\", true"
- [x] Mine / Family / Friend on each PC's own row — hosts/hearth-ui/apps/settings/src/pcs.rs: "fn kind_seg<'a>(p: &Pal, pc: Option<&Pc>) -> Element<'a, Msg>"
- [x] A family member's PC says they say OK on their PC before a change — hosts/hearth-ui/apps/settings/src/pcs.rs: "a family member's: they say OK on their PC before a change"
- [x] Let my other PCs change this PC's settings (only your own devices; on unless turned off) — hosts/hearth-link/src/state.rs: "pub remote_settings: bool"
- [x] Changes made from another PC: how many today and from which PC, and the list — hosts/hearth-link/src/remote_settings.rs: "pub fn note_change(dir: &Path, from: &str, what: &str, at: u64)"

## 2. Another PC's settings
- [x] The page's title with " · <PC>" — hosts/hearth-ui/apps/settings/src/pcs.rs: "pub fn crumb_suffix(a: &App) -> Option<String>"
- [x] The orange line: you're changing <PC>'s settings from this PC, each change saved there at once and in its change history; Back to this PC — hosts/hearth-ui/apps/settings/src/pcs.rs: "Each change is saved on {} at once, kept there, and shows in its change history."
- [x] The page itself with that PC's values (its Display, Sound, Power…) — hosts/hearth-ui/apps/settings/src/cats/system.rs: "if run::target().is_some() && input.is_empty() {"

## 3. The PC picker
- [x] "Change the settings of": this PC (you are here), each of your PCs with On / Asleep ("picking it wakes it"), family PCs marked, ✓ on the one picked — hosts/hearth-ui/apps/settings/src/pcs.rs: "Change the settings of"
- [x] Picking an asleep PC wakes it — hosts/hearth-ui/apps/settings/src/pcs.rs: "An asleep PC: woken at once"

## 4. An asleep PC
- [x] "<PC> is asleep, so its settings can't be changed right now" with what it had when it was last on (and when), Wake it, Back to this PC — hosts/hearth-ui/apps/settings/src/pcs.rs: "Below is what it had when it was last on"
- [x] What it had when it was last on is kept and shown — hosts/hearth-ui/src/run.rs: "fn remote_read(cmd: &[String], t: &Target) -> Output"
- [x] Those settings drawn greyed (and can't be pressed; they still scroll) — hosts/hearth-ui/apps/settings/src/frame.rs: "if crate::pcs::asleep(a) {"
- [x] "Waking it over your home network", and its settings open by themselves once it's on — hosts/hearth-ui/apps/settings/src/pcs.rs: "Waking it over your home network"

## 5. A family member's PC
- [x] The line: a family member's PC, they say OK on their screen before each change, nothing of yours goes onto it — hosts/hearth-ui/apps/settings/src/pcs.rs: "they say OK on their screen before each change"
- [x] "Waiting for their OK on his PC: Dark → Light" on the setting's own row — hosts/hearth-ui/apps/settings/src/pcs.rs: "Waiting for their OK on {}: {what}"
- [x] What they see on their PC: "<you> wants to change … on this PC" with Allow, Not now, Always allow — hosts/hearth-link/src/remote_settings.rs: "Always allow {who}"
- [x] "Always allow" lasts until they turn it off: kept across restarts, listed on that PC with Stop allowing — hosts/hearth-ui/apps/settings/src/pcs.rs: "Stop allowing"
- [ ] Mantel's Settings: the PC picker, the other-PCs pages and Stop allowing (Settings in Rust has them; red flag 24 asks for both Settings apps)
- [x] Nothing changes there without that OK (looking needs one Allow an hour) — hosts/hearth-link/src/remote_settings.rs: "pub fn family_gate(dir: &Path, peer: &str, who: &str, what: &str, now: u64)"

## 6. A change made
- [x] "✓ Saved on <PC>: <what>" with Undo (when it went through the change history) — hosts/hearth-ui/apps/settings/src/pcs.rs: "✓ Saved on {}: {}"
- [x] "Changed from this laptop just now" under the setting that changed — hosts/hearth-ui/apps/settings/src/pcs.rs: "Changed from this PC just now"
- [ ] The Saved, Undo, Waiting and Changed words checked on every page of another PC (a page's change gets them when its program is recognised as a change, hosts/hearth-ui/src/run.rs kind_of; one that isn't recognised still changes that PC but says nothing)

## 7. Update all Hearth apps
- [x] Updating all Hearth apps: how many done on this PC and your other PCs, nothing restarts by itself, Stop — hosts/hearth-ui/apps/settings/src/pcs.rs: "Updating all Hearth apps"
- [x] Each PC's apps, each with from → to, Downloading / Installing / Waiting, a bar and its percent, Done for the ones up to date — hosts/hearth-ui/apps/settings/src/pcs.rs: "\"downloading\" => \"Downloading\""
- [x] An asleep PC: "Waking it to update" with what it will update — hosts/hearth-ui/apps/settings/src/pcs.rs: "Waking it to update"
- [x] Each PC runs the Hearth Store's own Update all with no window, Hearth Link last, nothing restarted — hosts/hearth-ui/apps/store/src/parts.rs: "pub fn install_quiet"
