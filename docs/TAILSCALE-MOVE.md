# Moving off Tailscale onto the Hearth network

The owner (Dec 9, 2026): "EVERYTHING that used the Tailscale need to use the New hearth link"; Dec 10: "Finish the
Hearth Network / Hearth Link and remove Tailscale so we can [get] the PC remote play up and going and our replacement
to Sunshine, All the AI server stuff etc. needs to be set up to auto connect". ROADMAP: "The Hearth network" and its two
sub-items. This file is the first step the roadmap names: **every place the code still asks Tailscale for something**,
each with what replaces it. Tailscale itself is only retired once this list is empty and the owner has tried it.

## What replaces it

The Hearth network (Hearth Link, `hosts/hearth-link/src/net.rs`): each of your own devices gets a private address in
10.77.0.0/16 on the `hearth0` device and a name `<device>.hearth`, end to end encrypted, directly or through Hearth
Link's relay, no account, no code. `hearth-link call net.status` answers
`{on, running, address, host, peers: [{id, name, host, address, connected, relay}]}`.

One shared way to ask, so no app reads Tailscale or Hearth Link on its own:
- Python: `hearth_net.py` (`peers()`, `me()`, `reach_ok(addr)`, `name_of(addr)`), beside hearth_settings_io.py.
- Rust: `hearth_ui::net` (the same four), for the Rust apps.
Both read Hearth Link's net.status first and Tailscale's `status --json` only while a PC still has it, marking which
each device came from, so every app works during the move and the Tailscale half is one place to delete at the end.

"Tailscale only" (a service's reach) becomes **"Your devices only"**: the Hearth network's `hearth0` (10.77.0.0/16)
and, while it's there, Tailscale (100.64.0.0/10). The saved word "tailscale" keeps meaning that (red flag 9: a
setting never changes by itself); new choices are saved as "mine".

## The list (Dec 10, 2026)

### 1. Finding your devices (who's on, at what address)
| Where | Asks | Moves to |
|---|---|---|
| hosts/pc-remote-play/src/main.rs, link.rs | `tailscale status --json`, merges Tailscale-only PCs, `ts:<addr>` ids, MagicDNS names | net.status peers (`.hearth` names); Hearth Link's tunnel already needs no Tailscale |
| hosts/hearth-link/src/tailnet.rs, family.rs, state.rs | pairs PCs on the same Tailscale account; family view shows Tailscale address | pairing stays Hearth Link's own (codes, family); the "same Tailscale account" pairing is retired with Tailscale |
| hosts/hearth-theater/src/remote.rs, jf.rs | finds Jellyfin on your Tailscale devices | net.status peers + the server's `.hearth` name |
| hosts/linux/desktop/shell/hearth_netshares.py, FileManager.qml | opens shares by Tailscale name (`.ts.net`) | `.hearth` names |
| hosts/linux/desktop/shell/hearth-ai-share, SetAIDescribe.qml, settings cats/ai.rs | AI peers "through Tailscale" | net.status peers ("over the Hearth network") |
| hosts/hearth-ui/apps/task-manager/src/devset.rs, TaskManagerView.qml, resmon (feed.rs, main.rs), ResourceMonitorView.qml | show Tailscale's devices | show the Hearth network's devices |
| hosts/android-tv/.../Tailscale.kt | reaches the PC through Tailscale | the PC's `.hearth` name through Hearth Link on the TV |

### 2. Who may reach a service ("Tailscale only")
| Where | Asks | Moves to |
|---|---|---|
| os/system_files/usr/libexec/nimbus/hearth-home-server-helper, hearth-server-rules | firewall: allow from tailscale0 / 100.64.0.0/10 (tsOnly) | allow from hearth0 / 10.77.0.0/16 too ("Your devices only") |
| hearth-home-server, SetHomeServices/Shares/Apps/Safety.qml, settings cats/hs/* (services, sharing, safe, overview) | reach "tailscale" for Jellyfin, shares, apps | reach "Your devices only" |
| hearth-vnc, hearth-remote-desktop, SetRemote(Desktop).qml, settings gaming/remote.rs, system_more.rs | remote desktop and remote play reach "Tailscale only"; `tailscale ping` for the link check | "Your devices only"; the link check from Hearth Link (direct or relay) |
| os/system_files/usr/lib/systemd/system/hearth-ollama.service, hearth-dns-client.service, hearth-home-server-receive.service | start after tailscaled; listen on its address | start after hearth-link; listen on the Hearth network too |
| settings cats/privacy.rs, SetFirewall.qml | firewall's Tailscale row | a Hearth network row |

### 3. Tailscale's own features
| Feature | Where | Moves to |
|---|---|---|
| Receive files (Taildrop) | hearth-taildrop.service, SetHomeTailscale.qml, net_ts.rs | Hearth Link's file sending (xfer.rs), already there |
| Wake from away | hearth-home-server (wakeFromAway) | Hearth Link's wake (apps.rs WAKE_TRIES: a PC on the home network wakes the one asleep) |
| Exit node | hearth-home-server (exitNode) | **the owner, Dec 10: "Build our own"**: the Hearth network's own "use my home internet" (a PC of yours carries another device's internet) |
| HTTPS address (Bitwarden server app) | hearth-server-apps | **the owner, Dec 10: "Hearth makes the certificate"**: your own Hearth certificate authority, trusted by your devices, signs each PC's `<pc>.hearth` name (built: see "HTTPS on the Hearth network" below) |
| Sign in, accounts | SetHomeTailscale.qml, hearth-home-server ts-signin, sections.rs "hs-tailscale" page | the page goes when the list is empty; Settings › Your devices › Hearth network is the one place |

### 4. Only shows or logs it
hearth-core/src/logs.rs (Send logs lists Tailscale), hearth-tasks / hearth-resmon labels, server view.rs / draw.rs /
ServerDash.qml / ServerDetail.qml ("Tailscale and the web page"), passwords app (says "reached over Tailscale"),
os/recovery/src/build.sh (masks tailscaled), CI: desktop-test.yml, base-peppermint.yml, remote-record.yml. Each
follows its feature above; Send logs lists the Hearth network instead.

## HTTPS on the Hearth network

The owner, Dec 10, 2026: "Hearth makes the certificate". Bitwarden's apps (and browsers' password extensions) only
talk https; Tailscale used to give a PC an https name (`tailscale serve`). Now each person has their own **Hearth
certificate authority** (CA), which their own devices trust, and it signs each PC's `<pc>.hearth` name.
Code: `hosts/hearth-link/src/cert.rs` (Hearth Link), `hearth-server-apps` (the app's https front), both Settings apps'
Hearth network page and the Server apps card. Tests: cert.rs's unit tests, `hosts/linux/test/test_hearth_https.py`.

**The design (the simplest safe one)**
- **One CA per person, its key on one device only.** It's made once, on the first of your devices that needs a
  certificate (the PC that serves Vaultwarden, usually), or with Settings › Hearth network › Make it now. Its
  private key (ECDSA P-256) stays in that device's Hearth Link folder (`~/.local/share/nimbus/link/cert/ca.key`,
  0600, folder 0700) and never leaves it: never over Hearth Link, never in a log, a note or a repo. No intermediate
  CAs: one key in one place is the least to get wrong, and a signing request is a quick Hearth Link call.
- **It can only vouch for Hearth names.** The CA certificate (10 years) carries name constraints: `*.hearth` names and
  10.77.0.0/16 addresses only. Even a CA key that somehow got out could never sign a real website's name, so trusting
  it is safe in a way a general CA isn't (tested with openssl in CI).
- **Each PC that serves https gets its own certificate** for exactly its `<pc>.hearth` name and its 10.77 address
  (IP SAN), a server certificate for 30 days. The PC makes its own key; only a signing request (public) goes to the
  CA's device, over Hearth Link, between your own devices only (Mine; family and friends are refused). The CA's device
  works out the names itself from who is asking (the connection's pinned key) and refuses any other name.
  The PC keeps `cert/tls.pem` (its certificate, the CA's, its key; 0600).
- **Renewed by itself**: Hearth Link looks a few minutes after it starts, then every 6 hours, and makes it again
  when 10 days or fewer are left, or the PC's name or address changed. Failing (the CA's device asleep) only means
  trying again next time; the current one keeps working until it ends, and Settings says so with Renew now.
- **Your devices learn the CA's certificate** (public) by asking each other (`net.cert.ca`), so every one of them can
  trust it. A new CA is only made when every device of yours answered and none has one (or you ask for it): an asleep
  device that already holds one is never silently replaced. If the CA's device is gone for good (wiped, sold), Make it
  now on another PC makes a new one there, and each device trusts the new one once.
- **Trusting it** (Settings › Hearth network › Trusted on this PC › Make it trusted): Hearth Link gives a short root
  script (the CA's certificate into `/usr/local/share/ca-certificates/hearth/`, then `update-ca-certificates`), run
  with the admin password once through polkit's own box, the same way as the network's own setup. Whether this PC
  trusts it is read from the system's bundle (`/etc/ssl/certs/ca-certificates.crt`) every time, never remembered.
  Nothing that starting the PC needs is touched. Hearth doesn't manage Firefox's or Chromium's own certificate stores
  today, so a browser that keeps its own list needs the CA added in its settings (Hearth's Firefox: a follow-up for
  its policies, `Certificates.Install`).
- **Phones**: Settings › Hearth network › Your phone › Save it puts `Hearth certificate authority.crt` in Downloads.
  Android: Settings › Security › Encryption & credentials › Install a certificate › CA certificate. iPhone: open the
  file, install the profile (Settings › General › VPN & Device Management), then turn it on in General › About ›
  Certificate Trust Settings. The Bitwarden app then accepts `https://<pc>.hearth:8223`.

**Using it: Vaultwarden.** Its catalog entry has an https port (8223). While it's on, `hearth-app-https@vaultwarden`
(a user unit of its own: enabled only while the app is on, started and stopped with it, never part of starting the PC)
listens on this PC's Hearth address only, with this PC's certificate, and passes each connection to Vaultwarden's own
port on 127.0.0.1; it loads a renewed certificate without a restart. Vaultwarden itself is unchanged: its own address,
and Tailscale's (`tailscale serve` to it) keep working while Tailscale is still there, so both work during the move.
The Server apps card shows "Secure address on the Hearth network" live: `https://<pc>.hearth:8223` with Copy when
it answers, otherwise why (the network off: Open Hearth network; no certificate yet or it needs making again: Try
again) and whether this PC trusts the CA. No other server app used Tailscale's certificate.

**Hearth Link calls.** UI: `net.cert.status` (live: `{host, address, ca: {known, here, holder, holderId, id,
notAfter}, trusted, cert: {there, valid, names, ips, notAfter, daysLeft, renewDue, why, file}}`), `net.cert.issue
{make?}`, `net.cert.trust.script` (`{run, script, remove, status}`), `net.cert.ca.save`. Between your own devices:
`net.cert.ca`, `net.cert.sign {csr}`. Errors are plain words with what to do ("…is on Chris's PC, which didn't answer.
Wake it, then try again").

**Ships** as a Hearth Store update of Hearth Link (the CA, the certificates, the calls), the Settings apps and the
home server's helpers (hearth-server-apps, hearth-link-settings): no Hearth OS release. **Needs trying on a device**:
trusting the CA on a PC (the password box), Vaultwarden at `https://<pc>.hearth:8223` from Bitwarden on another PC
and on a phone with the CA installed, and a renewal (or Renew now) while it runs. The firewall's Hearth network row
(list item 2) must let 8223 in on `hearth0` on a PC whose firewall is on.

## Order (the owner's: PC Remote Play first, then the AI servers connecting by themselves)

1. `hearth_net.py` and `hearth_ui::net`, with tests (both halves, and a PC with only one of them).
2. PC Remote Play: its PC list from the Hearth network (no `ts:` entries), reach "Your devices only".
3. The AI servers: hearth-ai-share, Ollama and the home server's AI found by `.hearth` name, listening there.
4. The home server's services and shares, Theater's Jellyfin, Files' network places.
5. Remote desktop, Task Manager, Resource Monitor, logs.
6. Taildrop and wake from away to Hearth Link's own; the exit node and HTTPS built (the owner's answers, Dec 10).
7. The owner tries it with Tailscale off on his PCs; then Tailscale's pages, services and package go (a Store update
   for what's on PCs now; the image at the next ISO).

The Sunshine replacement (Hearth's own game streaming host: research in hearth-workspace issue #10) is its own job
after step 2, so PC Remote Play works over the Hearth network with Sunshine first.
