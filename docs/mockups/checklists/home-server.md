# Home server, borrowed from ZimaOS (approved Dec 3, 2026)

The owner, Dec 3: "Let's do all of it", "This will enhance our server side"; on the six boards: "Looks good". Sources:
hearth-workspace `hearth/mockups/2026-12-03-home-server`. Server mode on Debian (ServerDash.qml and its pages, the
Mantel Store part; hearth-server-mode and hearth-server-apps beside it; root work in the Home server helper part).

Mockups: home-server/1-dashboard.png, home-server/2-server-apps.png, home-server/3-drives.png,
home-server/4-photo-backup.png, home-server/5-sharing.png, home-server/6-away-and-use.png
Release: next

## How it ships (red flag 14)
- [ ] Mantel Store update: the dashboard tiles and the five pages (they live in Mantel's shell folder with Server mode)
- [ ] Session Store update: Server mode starts the Store's Mantel copy of server-mode.qml (hearth-part), the built-in one when it doesn't come up
- [ ] Home server helper Store update: the root parts (adding a drive to the pool, the fast drive for apps)
- [ ] The server apps list published with the Hearth Store (store branch), the built-in list when it can't be read
- [ ] No app is installed by itself (red flag 15): every server app stays off and not installed until Get

## 1. The dashboard
- [ ] The new tiles join today's: Server apps, Drives, Photo backup, Sharing, Away from home (A opens each)
- [ ] Status line: "All good · N services running", then devices connected, up for, N server apps, drives healthy
- [ ] Server apps tile: names of three running apps "and N more", chip "N running", big "N apps running", "<app> has an update"
- [ ] Drives tile: pool name and kind (mirrored), chip Healthy / Watch, big "X TB of Y TB used", "N drives · all healthy · checked <time>"
- [ ] Photo backup tile: Immich · N phones, chip Up to date, big "N new today", the phones and "last at <time>"
- [ ] Sharing tile: "Folders and links", chip "N links", big "N links shared", the busiest link and how often it was opened today
- [ ] Away from home tile: Hearth Link · Tailscale, chip On, big "N devices away", where they are
- [ ] Footer: A Open, X Restart service, Y Pause or resume, ☰ Settings, B Play (Game Mode)

## 2. Server apps
- [ ] Header: icon, "Server apps", "N running on this PC · each in its own container · their settings backed up every night", Search apps
- [ ] Kinds: All · N, Yours · N, Media, Photos, Files, Smart home, Games, Downloads, Tools (LB RB moves between them)
- [ ] App cards in a grid: coloured letter icon, chip (Running / Update / Get), name, one line on what it does
- [ ] Apps: Jellyfin, Immich, Nextcloud, Home Assistant, Sunshine, AdGuard Home, Paperless, Vaultwarden, Minecraft server, qBittorrent, Navidrome, Uptime Kuma (and the catalog's others)
- [ ] The selected card has the orange ring; its panel: icon, name, size, memory it uses, where it comes from
- [ ] "Hearth will: …" what it sets up (its folder on the Drives pool, Tailscale only, your Hearth sign-in, settings backed up)
- [ ] Get <app> and More about it buttons (Get installs and turns it on; Open when it's there)
- [ ] Each app's settings backed up every night
- [ ] Footer: A Get or open, X Settings for this app, Y Search, LB RB Kinds, B Back to the dashboard

## 3. Drives
- [ ] Header: "Drives", 'Pool "<name>" · N drives · mirrored in pairs (safe if one drive in a pair dies)', chip Healthy
- [ ] Pool bar "<NAME> · X TB OF Y TB USED" with what uses it (Media, Photos, Games, Server apps) and what's free
- [ ] The drives: a card each (Drive N, model · size, Healthy / Watch it, temperature)
- [ ] The warning line for a drive wearing out (spare spots moved this month), checked every night
- [ ] Add a drive: "New drive found: <model> · <size>", "Empty · plugged into <port>"
- [ ] Its four choices: More space, Safe copy (mirror), Fast drive for apps, Its own drive (as drive E: on Hearth OS)
- [ ] "Nothing on a drive with files on it is ever wiped without asking twice, and showing what's on it."
- [ ] Set it up and Not now
- [ ] Footer: A Select, X Check a drive now, Y What's using the space, ☰ Drive settings, B Back

## 4. Photo backup
- [ ] Header: "Photo backup", "Immich · N photos and N videos · X GB on the Drives pool", chip Up to date
- [ ] Phones: each with last backup time, how many today, over Wi-Fi / Tailscale, Backing up chip and its switch
- [ ] A phone not set up yet: "scan the code in the Immich app" and Add phone
- [ ] Today: the newest photos in a row, "N new · faces and places found by the AI on this PC, nothing leaves home"
- [ ] From iCloud: "Bring your iCloud photos home", the one-time copy then new ones keep coming (Hearth's iCloud mover), progress bar, "N of N copied · about N h left"
- [ ] Keep safe: A second copy on Hearth Storage, Free up space on the phone after backup, Videos too (switches)
- [ ] Footer: A Select, X Add a phone, Y Open Immich, ☰ Settings, B Back

## 5. Sharing
- [ ] Header: "Sharing", "N shared folders · N links · N locked folder", + New link
- [ ] Shared folders (on your home Wi-Fi and Tailscale): folder, who can reach it and its address, Read / Read and write / Only you, switch
- [ ] Links (for anyone, anywhere): name, address, end date / downloads limit, password, opened N times today; chip (Ends in N days / Upload on / N of N), Copy
- [ ] Drop files here: on any shared folder, from this PC, your phone, or a link's page
- [ ] Locked folder: Private, "Locked · opens with your password · encrypted on the drives", Unlock; locks again after 15 minutes and when the PC sleeps
- [ ] Footer: A Select, X New link, Y Lock or unlock, ☰ Settings, B Back

## 6. Away from home
- [ ] Header: "Away from home", "Hearth Link · Tailscale · nothing is open to the internet unless you share a link", chip On
- [ ] Your devices away: name, where and what it's using, how quick (ms), Connected / Asleep with last seen
- [ ] Add a device: a QR code, "Scan with the phone's camera", installs Hearth Link (or Tailscale) and signs it in, no passwords or router settings
- [ ] What each app is using: App, Processor (bar and %), Memory (bar and size), Disk, Network (speed and direction)
- [ ] "Tap an app to restart it, pause it, or give it more or less memory." (each does that)
- [ ] Footer: A Select, X Add a device, Y Restart an app, ☰ Settings, B Back
