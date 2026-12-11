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
| HTTPS address (Bitwarden server app) | hearth-server-apps | **the owner, Dec 10: "Hearth makes the certificate"**: your own Hearth certificate authority, trusted by your devices, signs each PC's `<pc>.hearth` name |
| Sign in, accounts | SetHomeTailscale.qml, hearth-home-server ts-signin, sections.rs "hs-tailscale" page | the page goes when the list is empty; Settings › Your devices › Hearth network is the one place |

### 4. Only shows or logs it
hearth-core/src/logs.rs (Send logs lists Tailscale), hearth-tasks / hearth-resmon labels, server view.rs / draw.rs /
ServerDash.qml / ServerDetail.qml ("Tailscale and the web page"), passwords app (says "reached over Tailscale"),
os/recovery/src/build.sh (masks tailscaled), CI: desktop-test.yml, base-peppermint.yml, remote-record.yml. Each
follows its feature above; Send logs lists the Hearth network instead.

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
