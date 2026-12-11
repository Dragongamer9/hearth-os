# Hearth Mods: Nexus Mods and Wabbajack

## The Mod Manager (the new window, pure Rust)

Our Mod Manager (the owner, Nov 26, 2026: "We need to update our Mod manager as well to make it way better"; the approved
boards docs/mockups/mod-manager, checklist docs/mockups/checklists/mod-manager.md) is the new `hearth-mods`:
`hosts/hearth-ui/apps/mods`, an iced app made of blocks like Hearth's other apps. It keeps the program's name and every
command line below (the nxm handler, `--play-modded`, `--organizer …`, `--serve` for Game Mode), because those now live
in the library (`hosts/hearth-gaming/src/mods_app.rs`, shared by both windows); the Tauri page stays until the image
moves over. It ships as the Hearth Store's `hearth-mods` part (quick-update.yml builds it with Hearth's pure-Rust apps).

- `src/back.rs`: every call goes through `mods_app::route` off the window's thread; the game list (the library and the
  organizer's instances) and a game's page (the organizer's summary, snapshots, crash logs, saves).
- `src/logic.rs` (tested): Sort with LOOT's masterlist (used only at its pinned commit and SHA-256; until pinned, the
  plugins' own masters) and the reason for each move; snapshots of a whole setup in `<instance>/.hearth/snapshots/`
  (the profile's lists and INIs and each mod's version, never mod files) with what going back changes and going back
  (tonight's setup becomes a snapshot first); Skyrim SE saves read for their plugins (LZ4); Crash Logger SSE / F4SE and
  .NET Script Framework logs read in plain words.
- `src/sources.rs`: Find mods across Nexus Mods (your own key, as before), Thunderstore (no account), mod.io and
  CurseForge (keys typed in Accounts, kept in the keyring with `secret-tool`; CurseForge's needs Hearth's own key, which
  the owner applies for); update checks with each mod's changelog (nothing installs by itself); Describe it with Hearth
  AI (Colibri from `~/.config/nimbus/ai-engines.json`, Ollama the fallback); the home server's Mods folder for downloads.
- `src/pages.rs`: the boards' pages; `--fullscreen` (Game Mode) or `--tv` is the controller view (board 7).
- Its own notes: `~/.local/share/nimbus/mods/manager/` (updates found, Describe it's last answer, an open installer);
  its settings `~/.config/nimbus/mods.json` through the safe writers (red flag 9).

Hearth Mods (`hearth-mods`, `hosts/hearth-gaming`) came in 0.6.1 with Controller Lab and Saves. For 0.6.5 it gets
Nexus Mods downloads, a choice of how mods go into a game, and Wabbajack modlists. After 1.0 the page was laid out
again, game first (below).

## The page

A rail on the left has the sections (LB / RB): **Library**, **Modlists**, **Downloads**, **Organizer**, **Accounts**
and **Settings**; on a game's page it also has the games' covers, to switch game.

- **Library**: your moddable games as art cards (the library's pictures: the art cache's copy, sent to the page as a
  `data:` address by the `art` call), modded ones first. A game opens with its **hero**: its art, how many mods are on,
  how healthy the load order is (fully overridden mods, plugins missing masters), when the mods last went in
  (`deployedAt`) and how, and the actions: **Play modded** (`play`: Steam games through Steam, others through
  `hearth --windowed --play`), **Deploy** (how mods go in), **Add mods**, **Browse Nexus**, **Install a modlist**
  (Wabbajack games) and ⋯ for the rest.
- Under it, the **mod list** is a priority ladder (lower wins): on/off switches, badges for what a mod overrides, what
  overrides it and updates on Nexus, search and filters (on, off, conflicts, updates). The selected mod's
  **conflict lens** marks the mods it beats and the ones that beat it. Mouse and touch drag a mod by its handle;
  with a controller, A picks a mod up, up/down moves it, A drops it, B puts it back; X turns it on or off, Y has the
  rest. The **details panel**: about (its Nexus page's summary, endorsements and version through `nexus_mod`, files,
  where it goes), conflicts file by file (`mod_conflicts`, or the organizer's `conflicts`) and your notes (`set_note`).
- A game with a Hearth Mod Organizer instance shows the organizer's list in the same place, with its separators, the
  Plugins tab and the profile in the hero; the **Organizer** section lists every instance.
- **Modlists**: installs in progress with each file Hearth fetches and its state, the sign-ins the list needs, then
  the featured (official) lists and the gallery with search and game filters. **Downloads** groups the queue into
  needs you, downloading and finished. **Settings**: the Wabbajack engine, adult lists, the Nexus account.

### Play modded and Add to Steam (`src/launch.rs`)

- **Play modded** runs `hearth-mods --play-modded <game>` (from the window, and from Game Mode through the worker):
  a game with an organizer instance through the organizer (the mods laid over it while it runs); a game on Hearth
  Mods' own list through its script extender when it's in the game folder (`skse64_loader.exe` for Skyrim SE: Steam's
  own Play only ever starts `SkyrimSELauncher.exe`), else through Hearth (`nimbus --play-now`). Windows programs run
  with hearth-proton-run (offline, the built-in GE-Proton unless picked otherwise; docs/OFFLINE-PROTON.md; umu-launcher only where it isn't installed) in the game's Steam prefix, with
  the Proton the prefix was made with (`compatdata/<app>/version`: the same Steam Proton or GE-Proton; Proton -
  Experimental for a Valve-made one without a match), `SteamAppId` and Steam's folder so a Steam DRM game finds the
  running Steam client. A prefix of Hearth's own (a Wabbajack list's) keeps the Proton Hearth noted in it
  (`hearth-proton.txt`); a new one gets the Proton detector's pick (hearth-core `proton_pick.rs`, as Hearth Games: what
  worked, Hearth's table, the GE-Proton built into Hearth OS, Valve's newest). A start that fails within a few seconds
  comes back to the page as an error. The wait for the game skips helpers that aren't the game (the overlay's
  fuse-overlayfs, whose command line names the Data folder, and Hearth Mods itself).
- Every step (what ran, exit codes, the program's output) goes to Hearth's log and `mods/logs/launch.log`; Proton's
  log of each modded start is `mods/logs/steam-<app>.log`, and the worker's own output `mods/logs/worker.log`. Send
  logs has them all in "Hearth Mods (modded starts)".
- **Add to Steam** (a game's hero and ⋯): "<Game> (Modded)" (`--play-modded`), "<Game> — Hearth Mod Organizer"
  (`--organizer <instance> run`) and "<Game> — Mod Organizer 2" (`--run-mo2 <instance>`: the instance's
  ModOrganizer.exe under Proton). Hearth Mods keeps them in `mods/steam-shortcuts.json` and never writes Steam's files;
  Hearth Sync (docs/HEARTH-SYNC.md) makes them non-Steam shortcuts with the game's art in Steam's Game Mode, one per
  entry id, so adding again updates them; taking them out removes the shortcuts.

The look is the desktop's (theme.css tokens, Steam-style dark by default). The page is `ui/mods.html`, `ui/mods.css`
and `ui/mods.js`; opened in a browser it answers from its own sample data.

## Code

| File | What |
|---|---|
| `src/nexus.rs` | The account (a personal API key in `~/.config/nimbus/nexus.json`, mode 600), the v1 API through curl (address and key on curl's stdin, never its command line), `nxm://` links, the request quota, which Nexus game a library game is |
| `src/downloads.rs` | The download queue (`mods/downloads.json`): two at a time, resumable (`curl -C -`), survives closing the app; files in `mods/downloads/<nexus game>/` unless a modlist asks for its own folder and file name |
| `src/mods.rs` | Deploy modes per game: `hardlink` (default), `copy`, `overlay` (Beta Experimental); the link deploy (`sync_files`), unpacking and the fuse-overlayfs mount are shared with the organizer |
| `src/organizer/` | The Hearth Mod Organizer (below): `mod.rs` instances, profiles, mod list, installers, import, commands; `mo2.rs` MO2's files; `vfs.rs` the merged view, deploy, run; `plugins.rs` Bethesda plugins; `fomod.rs` FOMOD; `kinds.rs` the games it knows |
| `src/wabbajack.rs` | The modlist gallery, installs through jackify-engine, files it can't fetch (read from the .wabbajack too), MO2's ini, the list's Proton prefix, the library entry |
| `src/loverslab.rs` | LoversLab files downloaded by Hearth itself with your LoversLab website sign-in (below): signing in (here, or taking Hearth Browser's), reading a file page's download list, the file's address, files kept elsewhere, signed out and Cloudflare said plainly |
| `src/accounts.rs` | LoversLab, MEGA and Google sign-ins (`~/.config/nimbus/{loverslab,mega,google}.json`, made mode 600 before anything is written), OAuth with PKCE through the browser and a loopback address, what the engine gets in its environment |
| `src/guided.rs` | The guided Hearth Browser flow: Wabbajack's xxHash64, checking a downloaded file against the list, catching it in Hearth Browser's download folder, opening a page in Hearth Browser |
| `src/apps/mods.rs` | Every call by name (`dispatch`: the window's and Game Mode's), the command line, the nxm inbox |
| `src/service.rs` | The worker: one hearth-mods process holds the queue, the installs and the sign-ins and answers the others over a Unix socket |
| `hearth-core/src/hearth_mods.rs` | Game Mode's way in: `mods.call` asks the worker (starting `hearth-mods --serve` when none runs), only the calls in its list |
| `ui/mods.html`, `mods.css`, `mods.js` | The page (preview data when opened in a browser) |
| `hearth-core/src/library.rs` `modlist_games()` | Installed modlists in Hearth's library (`mods/modlists/<id>.json` + `.desktop`) |

The page uses the shared on-screen keyboard (`ui/osk`, copied to `hosts/hearth-gaming/ui/osk` by
`tools/osk-sync.py`; kit.js opens it with `HearthOSK.open` and leaves the controller to it while it's open) and the
standard Linux file chooser (tauri-plugin-dialog through the portal: Hearth Files in Hearth OS) for mod files,
folders and `.wabbajack` files. Hearth's own folder browser (`KIT.pickPath`) is only the fallback.

## Whole-game conversions (conv.rs)

One Fallout played inside another (board docs/mockups/mods-conversions, checklist mods-conversions.md):

- **Tale of Two Wastelands**: needs Fallout 3 (GOTY) and New Vegas with all DLC, each started once, and TTW's file
  from mod.pub (a free account: "Get it" opens it in Hearth Browser and the download is caught there, or Choose the
  file). Hearth's TTW installer (`ttw-installer`, SulfurNitride's ttw_linux_installer, GPL-3.0-only, built from its
  pinned commit by .github/scripts/ttw-installer-build.sh and shipped next to hearth-mods in its Store part) builds it
  natively into a New Vegas instance of its own, "Tale of Two Wastelands" (organizer::create_separate), with local saves.
- **Fallout 34** (Cobalt): needs Fallout 3 GOTY, New Vegas and Fallout 4 (Next-Gen 1.10.984) with all DLC, each in its
  own folder, the 15 required mods (looked for in the game folder and in the game's mods that are on), ~120 GB free.
  Its installer is hosted with Cobalt's permission on hearth-os's `mods-fallout34` prerelease and pinned in conv.rs
  (F34_VERSION, F34_URL, F34_SHA256). It runs as `Fallout34Setup.exe --silent --fo4 … --fo3 … --fnv … --out …` under
  Proton in Fallout 4's prefix, with the three games' mods laid over them, into a mod "Fallout 34" in Fallout 4's
  instance, switched on only in a profile "Fallout 34" (local saves). Play (`hearth-mods --conversion-play f34`)
  selects that profile, plays, and puts yours back.
- **A new Fallout 34 from Cobalt** (he posts them on his Discord; keeping ours current is our job): the owner sends the
  zip and adds it to the `mods-fallout34` release himself as `Fallout34_Installer_v<version>.zip` (it stays a
  pre-release; older zips stay there). From Mod Manager 1.18.6 (the owner, Dec 9, 2026: "have it to were it points at
  the newest version avalible") nothing else is needed: the Mod Manager asks that release which installer is newest
  (conv.rs `f34_refresh` / `f34_from_release`, at most every 6 hours and when a conversion starts) and checks the
  download against the SHA-256 GitHub holds for the file. The built-in pin (F34_VERSION / F34_URL / F34_SHA256 /
  F34_SIZE) is what's used with no internet and is never gone below; move it when the Mod Manager is next updated. Anyone converted sees it in Updates & going back; Update runs
  the installer's `--update` (only what changed).
- The long part runs as `hearth-mods --conversion ttw|f34` under systemd-inhibit (the PC doesn't sleep), outliving the
  window; where it is: ~/.local/share/nimbus/mods/manager/conversions/<id>.json and <id>.log. Pause / Go on stop and
  continue its process group; Stop and undo takes its own output folder away and the mods off the games.

## Nexus Mods

- Sign in with a personal API key (Accounts › Open my API key page › Paste my key). A Hearth app slug for
  Nexus' SSO sign-in needs Hearth registered with Nexus Mods; until then it's the personal key.
- **Free accounts**: every file comes from the site's **Mod Manager Download** button (Nexus' rule: the API's
  download link needs Premium, or the key in an nxm link). The button opens `hearth-mods --nxm <link>`
  (`hearth-mods-nxm.desktop`, `x-scheme-handler/nxm`), which drops the link in `mods/nxm-inbox/`; the open window takes
  it within a second, or a window opens on Downloads.
- **Premium**: Hearth asks the API for download links itself: a game's *From Nexus Mods… › Download a mod by its
  address*, expired links renewed, and Wabbajack lists without clicking.
- A finished download: *Install into a game…* unpacks it into the usual Install dialog, remembering where it came
  from (`ModRec.nexus`, for update checks later).

## Deploy modes (Games › a game › Links / Copies / Overlay)

- **Links** (default): hard links to Hearth's copy of the mod: no extra space, instant; a copy across drives. A game
  that edits a modded file in place edits Hearth's copy too (as Vortex).
- **Copies**: as Hearth Mods always did.
- **Overlay** (Beta Experimental): mods for the game folder go into `mods/<game>/layer/`, which fuse-overlayfs lays
  over the game folder; what the game writes there goes to `upper/`, so the game folder is never changed. Switching
  needs the game closed. `hearth-mods-remount.service` (user, at sign-in) runs `hearth-mods --remount`.
- Switching takes every mod out the old way and puts it back the new way.

## Wabbajack modlists

- The engine is **jackify-engine** (Jackify's native Linux wabbajack-cli; GPL-3.0 like Wabbajack and Hearth; source
  <https://github.com/Omni-guides/dev-jackify-engine>). The images put the newest Linux release in
  `/usr/lib/hearth/jackify-engine` (with `SOURCE.txt`); otherwise *Get the Wabbajack engine* downloads it into
  `~/.local/share/nimbus/tools/jackify-engine`. `$HEARTH_JACKIFY_ENGINE` overrides both.
- Gallery: `jackify-engine list-modlists --json` (cached 6 h). Install: `install --show-file-progress -m <repo/name>`
  (or `-w file.wabbajack`) `-o <folder> -d <downloads> -g <game folder>`, with `NEXUS_API_KEY`.
- Files the engine can't download (`manual_download_required` events): Nexus files become "needs-link" items in
  Downloads (Premium: downloaded straight away); files from other sites go through the guided flow below. When the
  engine's ones are all in the list's downloads folder, Hearth writes `{"command":"continue"}` to the engine.
- jackify-engine doesn't send LoversLab files through that step: without a LoversLab sign-in they just fail. So
  Hearth reads the list itself (the `.wabbajack` is a zip with the list in `modlist`; a gallery list's is in
  `~/Jackify/downloaded_mod_lists/`) and puts LoversLab and Vector Plexus files in the guided flow at once, while the
  engine downloads the rest. A line `Failed to download '<file>'` puts that file in the guided flow too, when the list
  gives it a page (not Nexus, the Wabbajack CDN or game files). If the engine stops with files missing, the install
  waits ("Needs files") and starts again by itself when they're all there (at most 3 times in a row; then Resume).

## Accounts (Accounts tab)

Each is signed in by you, kept in its own file in `~/.config/nimbus` readable by you only, given to the engine in its
environment (never on a command line, never in a log), and has its own **Sign out**. What the engine reads is
jackify-engine's own: `EncryptedJsonTokenProvider` takes the variable named after its key (`lovers-lab` →
`LOVERS_LAB`, `mega-login` → `MEGA_LOGIN`) when its own encrypted file isn't there.

| Account | What happens | Needs from the owner |
|---|---|---|
| Nexus Mods | As above (personal API key) | Nothing (SSO later: Hearth registered with Nexus) |
| LoversLab (Hearth downloads) | **Accounts › LoversLab**: your name (or email) and password, sent once to LoversLab's own sign-in form and never kept, or **Use Hearth Browser's sign-in** (signed in on loverslab.com in Hearth Browser with "Remember me"; also the way for two-step sign-in). Only LoversLab's sign-in cookies (`ips4_*`) are kept, in `~/.config/nimbus/loverslab-session.json` (mode 600). Then LoversLab files download by themselves (below) | Nothing |
| LoversLab (engine) | Sign in to LoversLab… opens LoversLab's sign-in in Hearth Browser; LoversLab sends you back to `http://127.0.0.1:47165/hearth-loverslab`, Hearth trades the code for a token (PKCE) and gives it to the engine as `LOVERS_LAB`, so its own LoversLab downloader (`api.loverslab.com`, scope `downloads`) fetches LoversLab files. Renewed with the refresh token before each install | **Hearth's own LoversLab OAuth client** (see below). Until then the section says "Not available yet" and LoversLab files go through the guided flow |
| MEGA | Not signed in, the engine gets MEGA's anonymous login (`{"login":null}`), so MEGA files download by themselves within MEGA's free transfer quota (MEGA limits anonymous downloads per IP over a few hours). Signed in (email and password typed in Hearth with the on-screen keyboard), Hearth works out the login MEGA's own client library uses (v2 accounts: PBKDF2-HMAC-SHA512 with the salt MEGA gives for the email, 100,000 rounds), checks it with MEGA, keeps only that (never the password) and gives it as `MEGA_LOGIN`; your account's quota applies. Accounts with two-step sign-in and pre-2018 (v1) accounts can't be used (Hearth says so) | Nothing |
| Google | jackify-engine downloads public Google Drive files without an account (and Wabbajack's CDN mirrors them); it has no Google sign-in and Jackify has none either. When Google says "quota exceeded" the file fails; signed in to Google, Hearth then downloads it itself through the Drive API with your account (`drive.readonly`) and checks it against the list | **Hearth's own Google OAuth client** (see below). Until then it says "Not available yet" and those files go through the guided flow |

Jackify itself has no LoversLab, MEGA or Google sign-in screen: its engine stores a MEGA login made with
`jackify-engine mega-login -e <email> -p <password>` (a password on a command line, which Hearth doesn't do) and has
Wabbajack's LoversLab downloader. Upstream Wabbajack (October 2026) has dropped its LoversLab API downloader: LoversLab
files are "downloaded in a browser" there (`Wabbajack.Downloaders.ManualSources`).

### What the owner registers (nothing is borrowed from Wabbajack)

LoversLab's OAuth app that jackify-engine names (client `0b543a01…`) is Wabbajack's; Hearth doesn't use it. Once
Hearth has its own clients, put them in the build (`HEARTH_LOVERSLAB_CLIENT_ID`, `HEARTH_GOOGLE_CLIENT_ID`,
`HEARTH_GOOGLE_CLIENT_SECRET` as environment variables when hearth-gaming is built) or, to try them on a device
first, in `~/.config/nimbus/oauth-clients.json` or `/usr/share/hearth/oauth-clients.json`:
`{"loverslab": {"clientId": "…"}, "google": {"clientId": "…", "clientSecret": "…"}}`.

- **LoversLab**: ask LoversLab's staff for an OAuth client for Hearth OS (LoversLab runs Invision Community; clients
  are made by its admins). Ask for: a **public** client (no secret) with **PKCE**, grant type **authorization code**
  with refresh tokens, scope **`downloads`** (the downloads API, `GET /api/downloads/files/<id>`), redirect URI
  exactly **`http://127.0.0.1:47165/hearth-loverslab`**. Mention it's for downloading the files Wabbajack modlists
  name, by signed-in users, the way Wabbajack did. LoversLab may say no (Wabbajack itself now sends people to the
  browser); then the guided flow stays the way.
- **Google**: in Google Cloud Console, make a project, enable the **Google Drive API**, set up the OAuth consent
  screen (app name Hearth OS, scope `https://www.googleapis.com/auth/drive.readonly`), then Credentials › Create
  OAuth client ID › **Desktop app**. Its client ID and secret go in as above (Google says a desktop app's secret
  isn't secret, but keep it out of the repo all the same). `drive.readonly` is a restricted scope: while the app is
  in Testing, add your own Google account as a test user (sign-ins then last 7 days); publishing for everyone needs
  Google's verification.

## LoversLab downloads by Hearth (loverslab.rs)

The owner, Dec 10, 2026: "LOVERS LAB MODS download bythemself like Nexus mods ones does for premium users, no need to
have to go to the website and do it if your signed into it". LoversLab is an Invision Community site with no public
download API for apps (the OAuth one above needs a client LoversLab's admins make), so Hearth does what the browser
does, with your sign-in:

- **Add mods › Paste a mod's address**: a LoversLab file page (`loverslab.com/files/file/<id>-<name>/`) is read
  (`?do=download`, the download list: each file's name, size and link, which carries the page's csrfKey). One file goes
  straight into the download queue; several are listed with a Download button each. The file's link is asked once
  without following: LoversLab answers with the file's own address, downloaded by the queue (progress, pause, resume,
  `curl -C -`, your sign-in sent only to loverslab.com) into the home server's Mods folder (`loverslab/`) or
  `mods/downloads/loverslab/`, and waits in "Waiting to go in" like a Nexus file. A run-out address is asked for again.
- **Modlists**: with the sign-in, each LoversLab file of a Wabbajack list (its page from `IPS4Mod`, the file by the
  list's name) goes into the queue by itself, into the list's downloads folder; one LoversLab won't give (a newer
  version on the page, a file on MEGA) stays in the guided flow with the reason.
- **Files kept elsewhere** (MEGA, Google Drive, MediaFire, Dropbox, OneDrive, Pixeldrain, Gofile, Patreon,
  SubscribeStar): said as such with **Open on <site>**; Hearth never pretends to fetch them.
- **Signed out** (the sign-in ran out): "Sign in to LoversLab again", with a button to Accounts and Try again after.
  **Cloudflare's browser check** (when LoversLab turns it on): said plainly, with Open the page.
- **Checked live** (red flag 18): opening Accounts asks LoversLab's front page with the kept sign-in (at most every two
  minutes; Check again asks now). "Signed in" shows only after LoversLab said so, with when; a sign-in LoversLab no
  longer takes turns into "Sign in again"; offline or Cloudflare's check says "Can't check" and why. Never saved: each
  start asks again.
- **Signing out** deletes `loverslab-session.json` (and any half-written copy) and stops watching Hearth Browser. The
  file is never logged, synced or put in Send logs; its cookies go only to loverslab.com addresses (`cookie_for`,
  `request`), never to MEGA, a CDN or any other site a file is kept on.
- Requests go through curl with the address, cookies and form on its standard input (never its command line), one
  page or file at a time, only for a file you (or a list you started) asked for, as "Hearth/<version>".
- Tests: `loverslab.rs` reads recorded Invision pages (a download list with two files, one file, a plain download
  button, signed out, Cloudflare, files on MEGA and Google Drive), curl's answers, a browser cookie file; choosing the
  file; keeping only LoversLab's cookies, mode 600; the live check's answers; signing out deleting the file; the
  sign-in never going to another site. CI's picture `mods-02b-loverslab` (`--ll-sample`).
- Not tried against the real site from here (no account is used in CI): the first real download is the device test.

## The guided Hearth Browser flow

For every file still not automatic (LoversLab until it's registered, Vector Plexus, "manual" download sites, MEGA or
Google files that failed, anything the engine reported failed that has a page): the modlist shows **"3 of 12
LoversLab files to fetch in Hearth Browser" › Fetch them**. Hearth opens the exact file page in Hearth Browser
(`/usr/bin/hearth-browser`, else the default browser), where you're signed in with your own browser session; you press
Download. Hearth watches the browser's download folder (your Downloads folder, and the folder chosen in Hearth
Browser's settings, read from its `prefs.js`), skips files still downloading (`.part`), and takes a file when it has
the list's name (or `name (1).ext`) or, when the list gives a hash, any finished file of the right size; it checks the
size and Wabbajack's xxHash64 (from the engine's event, or the `.wabbajack`), moves it into the list's downloads
folder, and opens the next page by itself. A wrong file stays where it is, with a note ("probably another version").
With a controller: A opens the page again, X "I have it: choose the file…" (checked the same way), Y skips for now
(skipped files come back at the end), B stops. When all are there the install carries on by itself.
- Afterwards: `ModOrganizer.ini`'s `gamePath` and `download_directory` as Wine `Z:` paths (backup next to it), the
  list's own prefix in `prefixes/wabbajack-<id>` with the Windows parts these lists need (`hearth-proton-run winetricks` with
  GE-Proton's own winetricks and the Proton every later start uses, the same sets Jackify uses), and a library entry that starts
  `ModOrganizer.exe` with hearth-proton-run by its full path (`GAMEID=umu-<steam app>`).
- Games Hearth knows: Skyrim SE / LE / VR, Fallout 4 / 4 VR / New Vegas / 3, Oblivion (and Remastered), Enderal SE,
  Starfield, Cyberpunk 2077, Baldur's Gate 3. Others install, but their prefix may need setting up by hand.
- Lists that don't use Mod Organizer 2 aren't set up yet. Collections (nxm://…/collections/…) aren't supported yet.

## Hearth Mod Organizer

Hearth's own mod organizer: a native Linux engine in Rust (`src/organizer/`) that works the way
**Mod Organizer 2** does and reads and writes MO2's own files, so an instance opens in both. Credit: MO2's design
and file formats come from [ModOrganizer2](https://github.com/ModOrganizer2) (modorganizer, its game plugins and
installer_fomod), GPL-3.0 like Hearth; no MO2 code is copied, it's written anew in Rust.

### What it does

- **Instances, MO2's layout.** One per game: `ModOrganizer.ini`, `mods/<mod>/` (each with `meta.ini`),
  `downloads/`, `profiles/<profile>/` and `overwrite/`; Hearth's own notes in `.hearth/`. New instances live in
  `~/.local/share/nimbus/mods/organizer/<id>/` (list: `instances.json` there); an existing MO2 folder is used in place.
- **Profiles**: `modlist.txt` (highest priority first; `+` on, `-` off, `*` the game's own), `plugins.txt` (`*`
  before active plugins in Skyrim SE / Fallout 4 / Starfield; just the active ones in older games, with
  `loadorder.txt`), `settings.ini` (`LocalSaves`, `LocalSettings`). Profile inis and saves are used while playing.
- **The game's folder is never changed.** The enabled mods are merged by priority (higher wins; overwrite on top)
  matching paths without regard to case, the way Windows and Wine see them (the game's own spelling of its folders
  wins, so `textures/` and `Textures/` are one folder). The winners are hard-linked into `.hearth/layer` and
  **fuse-overlayfs** lays it over the game's `Data` folder (the game folder itself for other games), with
  `overwrite/` as the layer that takes everything the game writes. Without fuse-overlayfs (or when it won't mount)
  the **links** fallback puts the files in the Data folder, setting aside each game file it replaces, and puts
  everything back afterwards; anything the game wrote there moves to `overwrite/`, so the folder ends byte-identical.
- **Profile files in the Proton folder** while it runs: the profile's `plugins.txt` (and `loadorder.txt`) in
  `AppData/Local/<game>/`, its own inis in `Documents/My Games/<game>/` (copied back to the profile afterwards), its
  own saves (the `Saves` folder links to the profile's `saves/`). The game's own files are set aside and put back.
- **Crash-safe.** What's deployed is written first (`.hearth/active.json`); a deploy left by a crash (or by hand) is
  undone at the next run, and at sign-in by `hearth-mods --remount` (`hearth-mods-remount.service`). Changes wait
  while the game runs through the organizer. It won't deploy over Hearth Mods' simple list for the same game.
- **Conflicts**: which mod wins each file, per mod "wins over" / "loses to" with counts and a file list;
  `.mohidden` files and folders are left out (hide / unhide); each mod's `meta.ini` never reaches the game.
- **Bethesda plugins**: the TES4 header of each `.esp/.esm/.esl` (master and light flags, masters, author,
  description; Oblivion's shorter header), the game's own masters and Creation Club plugins always first, masters
  before the rest, load indexes (`FE:xxx` for light plugins), missing masters (missing, off, or loading after),
  BSA/BA2 archives with the plugin that loads each. **Sort** keeps your order and only fixes what the game requires
  (masters first, every plugin after its masters). LOOT's masterlist isn't read yet.
- **Games**: Skyrim SE/AE, Skyrim (LE), Skyrim VR, Enderal SE, Fallout 4, Fallout 4 VR, New Vegas, Fallout 3,
  Oblivion, Starfield (after MO2's game plugins); any other game is "generic" (mods into its folder, no plugins).
- **Installers**: plain archives (the Data folder found through wrapping folders; files meant for the game's own
  folder, like a script extender's loader, are named in a note, since the organizer doesn't change that folder);
  **FOMOD** (`fomod/ModuleConfig.xml`, UTF-16 or UTF-8: steps, groups and their types, plugin types fixed or by
  pattern, condition flags, file/flag dependencies, visible steps, conditional installs, priorities, the mod's own
  requirements); **BAIN** basics (numbered sub-packages, `00` ones chosen by default).
- **Wabbajack lists run natively.** When a list finishes installing, `wabbajack.rs` hands its folder to the organizer
  (import; a list's own "Stock Game"/"Game Root" copy is used when it has one, its Proton folder is the list's
  `prefixes/wabbajack-<id>/pfx`). The list's library entry then starts `hearth-mods --organizer <id> run`; Windows
  MO2 stays as the fallback per list (`launcher mo2`). Any MO2 folder can be imported by hand too.
- **Play.** Each instance has a library entry (`mods/modlists/org-<id>.json` + `.desktop`, or the Wabbajack list's
  own), so Game Mode's Play button starts `hearth-mods --organizer <id> run`: mount the view, start the program,
  wait for it (and anything still running in the game's folder) to end, then take the view away. Windows programs
  start with `hearth-proton-run` in the game's Proton folder as Hearth starts Steam games (`GAMEID=umu-<app>`, `STORE=steam`,
  `PROTONPATH` chosen as in "Play modded" above, or `$HEARTH_PROTON`); without umu, Steam starts the game (`-applaunch`, no
  script extender). The executables list is the script extender's loader (SKSE, F4SE...) if it's in the game folder,
  the game, its launcher, and MO2's `[customExecutables]`. Default: the script extender, else the game.

### Commands (JSON)

`hearth-mods --organizer <args…>` prints one JSON object; errors are `{"ok": false, "error": "…"}` with exit
code 1. The Desktop Mods app calls the same thing (`invoke('organizer', {args})`; `organizer_run` starts `run` in
its own process). Game Mode screens can run the command line the same way.

| Command | Answer |
|---|---|
| `instances` | `{instances: [instance + {deployed, mods, modsOn}]}` |
| `games` | the game kinds it knows |
| `create <library game id> [--kind skyrimse] [--name T]` | a new instance for a library game (or its existing one): `{created, summary}` |
| `import <folder> [--name T] [--prefix <pfx>] [--wabbajack <job>]` | uses an MO2 folder in place: `{imported, notes, summary}` |
| `recover` | undoes every deploy left behind: `{recovered: [{id, result or error}]}` |
| `<inst>` or `<inst> summary` | the summary (below) |
| `<inst> mods / plugins / archives / executables / profiles / warnings / status` | one part of it: `{instance, <part>}` (`status` is `deployed`) |
| `<inst> conflicts [<mod>]` | per mod `{name, files, winning, losing, hidden, winsOver, losesTo}`; with a mod, its files `{path, status: wins/loses/alone/hidden, over / to, replacesGameFile}` |
| `<inst> enable / disable / remove <mod>` | `{summary}` |
| `<inst> move <mod> <priority>` or `move <mod> --by <±n>` | priority 0 is the lowest; higher wins |
| `<inst> hide / unhide <mod> <file>` | `.mohidden` |
| `<inst> plugin-enable / plugin-disable <plugin>`, `plugin-move <plugin> <place>`, `sort` | writes plugins.txt and loadorder.txt |
| `<inst> profile <name>`, `profile-create <name> [--from P]`, `profile-settings [--local-saves on/off] [--local-inis on/off]` | |
| `<inst> install <archive or folder or token> [--name N] [--choices JSON or @file] [--off]` | installs, or answers `{needs: "fomod", token, name, fomod, evaluation}` / `{needs: "bain", token, name, packages: [{name, default}]}` |
| `<inst> fomod <archive>` | unpacks and reads the installer only (same answer as `install` without choices) |
| `<inst> fomod-eval <token> --choices JSON` | `{evaluation}` for those choices |
| `<inst> cancel <token>` | throws an unpacked mod away |
| `<inst> deploy [--links]` / `undeploy` | puts the view in place by hand (overlay, or links) / takes it away |
| `<inst> run [--exe <title>]` | Play: `{ok, title, mode, exit, undeploy, notes}` once the game has ended |
| `<inst> launcher hearth/mo2` | what Play starts (mo2: Wabbajack lists only) |
| `<inst> forget` | takes it out of Hearth's list (its folder stays) |

Every changing command answers `{ok, summary, …}` (and `deployProblem` if a by-hand deploy couldn't be made again).

**Summary**: `instance` `{id, title, dir, game, gameName, gameDir, dataDir, prefix, libraryId, wabbajack, launcher,
profile, modsDir, downloadsDir, overwriteDir, plugins}`; `profiles` `[{name, active, localSaves, localInis}]`;
`mods` lowest priority first, then Overwrite: `[{id (the folder name: use it in commands), name, priority, enabled,
kind: mod/separator/unmanaged/overwrite, version, nexusId, installedFrom, plugins, files, conflicts: {winsOver,
losesTo, winning, losing}, hidden}]` (files and conflicts are null for mods that are off); `plugins` in load order
`[{name, active, implicit, master, light, mod, masters, author, description, loadIndex, missing: [{master, why:
missing/inactive/loadsAfter}], problem}]`; `archives` `[{name, mod, plugin, loaded}]`; `executables` `[{title,
binary, args, cwd, extender, from: game/mo2, present}]`; `deployed` null or `{mode: overlay/hardlink, target, since,
profile, running, byHand, mounted, notes}`; `warnings`; `sort: {loot: false, note}`.

**FOMOD for a controller**: `fomod` is `{name, image, info: {name, author, version, website, description}, requires,
required, steps: [{name, visible, groups: [{name, type: SelectExactlyOne/SelectAtMostOne/SelectAtLeastOne/SelectAll/
SelectAny, plugins: [{name, description, image, imagePath, files, flags, defaultType, patterns}]}]}], conditional}`
(steps, groups and plugins already in the installer's order). Choices are `[[[plugin indexes] per group] per step]`;
`evaluation` is `{steps: [{visible, groups: [{selected, types, problem}]}], flags, errors, files, choices}`: show
the visible steps one at a time, render each plugin with its current type (NotUsable greyed, Required fixed), send
each change to `fomod-eval`, and install with `evaluation.choices` when `errors` is empty.

### Not done yet

LOOT's masterlist (the sort helper only fixes what the game requires); files for the game's own folder (MO2's Root
Builder: a script extender's loader must be put in the game folder by hand, or come with a list's Stock Game); BSA
invalidation and archive order; Nexus downloads straight into an instance's `downloads/` and its download list;
mod categories, notes and update checks from `meta.ini`; FOMOD scripts (C# installers) and BAIN wizards; MO2's own
plugins (tools that run inside MO2) aren't run. Starfield's light/medium plugins need checking.
## In Game Mode

Mods are managed and installed from Game Mode itself, with the controller (`ui/index.html`, the "Hearth Mods in Game
Mode" block; host.info feature `mods`). Desktop Mode keeps the Mods window, and Game Mode can still open it (a game's
Mods screen › Open the Mods window) for installing from a file or folder.

- **A game's page**: a Mods card with its mods (A on one turns it on or off) on the Classic and Dragonfire game pages,
  and the keyboard & mouse Launcher's **Mods & saves** tab shows the same list. *All mods, Nexus Mods and modlists*,
  the game's ⋯ › Mods, or the Library's **Mods** button open the Mods screens.
- **A game's Mods screen** (LB / RB between tabs): **Installed** (A: turn on or off, move up or down, update,
  uninstall; X: on or off; conflicts show as "Overridden by …"; Check for updates follows Nexus' file updates;
  how mods go in), **Plugins** (Bethesda games, once the Mod Organizer engine gives them), **Nexus Mods** (Popular,
  New, Updated, Search with the on-screen keyboard, adult mods hidden unless shown; A on a mod opens its page with its
  files; Premium downloads it and installs it into the game when it's done; free accounts get the file's page in
  Hearth Browser for Mod Manager Download, and the file still goes in by itself when it arrives), **Modlist** (the
  game's Wabbajack list, its progress, Fetch them, Resume, Play).
- **The Mods section** (no game): **Games**, **Downloads** (A: pause, resume, install into a game, open its page,
  remove; X: pause or resume), **Modlists** (the gallery, Install with the default folders, the guided flow: Fetch
  them opens each file's page in Hearth Browser and moves on by itself; Skip; Stop), **Accounts** (Nexus with the API
  key typed or pasted on the on-screen keyboard; LoversLab and Google through Hearth Browser once registered; MEGA
  with email and password on the on-screen keyboard).
- **Quick Access** shows running mod downloads (select one to pause or resume) and modlists waiting for files.
- **Notifications**: a download finished, failed or needing a new link; a modlist installed or failed; files that
  need fetching. Selecting one opens the right Mods tab.

How it's wired: Game Mode calls `mods.call` (hearth-core `hearth_mods.rs`) with a call name from its list; the core
asks Hearth Mods' worker over `$XDG_RUNTIME_DIR/hearth-mods.sock` (mode 600) and starts `hearth-mods --serve` when no
worker runs. Whichever hearth-mods starts first is the worker (the Mods window or Game Mode's), and the other hands its
calls to it, so the queue and installs are never run twice and both show the same. The worker without a window stops
after 10 minutes with no calls, downloads or installs. Game Mode checks every 10 seconds (every 2 on the Mods screens)
without starting it, for the notifications. No folder browsing or file paths go through Game Mode.

**Hearth Mod Organizer in Game Mode** (hearth-gaming `organizer/gamemode.rs`; `HMA.org` is on): for a game with an
organizer instance (made in the Mods window's Organizer tab, or a Wabbajack list's game), `mods_of`, `toggle`,
`move_mod` and `remove_mod` answer from the instance's mod list (in Hearth Mods' summary shape, `deploy: "organizer"`),
so the Installed tab shows the organizer's mods; `organizer_game {id}` gives `{profile, profiles: [{id, name}],
plugins: [{name, enabled, master, light, implicit, mod, loadIndex, missing}] | null, instance, deployed, warnings}`
(null for a game without an instance: the screens show Hearth Mods' own list); `organizer_set_profile {id, profile}`,
`organizer_plugin_toggle {id, plugin, on}`, `organizer_plugin_move {id, plugin, by}`; `install_download` into such a
game installs into the instance and, for a FOMOD, answers `{fomod: {token, name, info, steps: [{name, groups: [{name,
type, options: [{name, description, type, image}]}]}]}}` (types as the defaults make them; BAIN takes its default
parts), finished by `organizer_fomod_finish {token, choices}`. All five are in hearth-core's `CALLS`; the full
command set (`organizer`, `organizer_run`) is the Mods window's only. CI (`tools/ui-check.js`) drives the screens with
the preview's stand-in for Hearth Mods and a pretend controller, and posts pictures (`SHOT hm-…`, release.yml's
ui-shots-mods job).

## Command line

```
hearth-mods --nxm <nxm://...>          the nxm handler
hearth-mods --nexus-key <key>          sign in
hearth-mods --downloads                the queue, as JSON
hearth-mods --deploy <game> <mode>     hardlink | copy | overlay
hearth-mods --remount                  overlays back (at sign-in)
hearth-mods --modlists                 the Wabbajack gallery, as JSON
hearth-mods --wabbajack-engine         download the engine
hearth-mods --page downloads           open on a tab (games, downloads, modlists, organizer, accounts; nexus opens accounts)
hearth-mods --organizer <args…>        the Hearth Mod Organizer, as JSON (above)
hearth-mods --serve                    the worker without a window (Game Mode starts it; it stops after 10 minutes idle)
```

## Not tested yet

Written without a Nexus account or a real Wabbajack install to try against (the build machine can't reach Nexus):
the queue, the engine's event and progress lines (taken from Jackify's own parser), MO2 under umu, and the overlay
on a real game need testing on Hearth OS. The Hearth Mod Organizer is tested in CI on fake games with synthesized
mods (priority, conflicts, MO2's files, plugin headers, FOMOD, import, a link deploy leaving the game folder
byte-identical, and the overlay where the runner has fuse-overlayfs); running real games through it (Proton, script
extenders, Wabbajack lists) needs testing on a device. The accounts and the guided flow were written without any LoversLab, MEGA
or Google account (CI tests the file checks, the queue, the hashes and that sign-in files are mode 600): the guided
flow with a real LoversLab account, the MEGA sign-in (the login format the engine reads), anonymous MEGA downloads,
and the LoversLab and Google sign-ins once registered need testing on a device. The Game Mode screens were tested
in CI with stand-in data: the worker under gamescope, Nexus search (the v2 API), installing from Nexus into a game,
and the notifications need testing on a device.
