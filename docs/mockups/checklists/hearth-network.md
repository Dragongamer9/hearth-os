# Settings › Hearth network (approved Dec 5, 2026)

The owner, Dec 5: "we have had nothing but problems with Tailscale is there a way we can make our own version and
intigrate it into Hearth Link?", "do it", then "looks good" to these boards. A private address and name for each of
your own Hearth devices, carried over Hearth Link (hosts/hearth-link/src/net.rs), with its own section under Hearth in
both Settings apps (red flag 24). Ships as Store updates of Hearth Link, Settings and Mantel, plus a system part for the
network's device (hearth-net-setup). Sources: hearth-workspace hearth/mockups/2026-12-05-hearth-network.

Mockups: hearth-network/network-1-off.png, hearth-network/network-2-setup.png, hearth-network/network-3-on.png, hearth-network/network-4-problem.png
Release: later

## Under it (no board)
- [x] Each of your own devices has one address that never changes, from its Hearth Link id — hosts/hearth-link/src/net.rs: "pub fn addr_of_id(id: &str) -> Ipv4Addr"
- [x] Only your own devices, and only their own address to this device's — hosts/hearth-link/src/net.rs: "pub fn may_come_in(p: &[u8], theirs: Ipv4Addr, me: Ipv4Addr) -> bool"
- [x] Off until turned on; on is only remembered once it really started — hosts/hearth-link/src/net.rs: "\"net.set\" => {"
- [x] The network's device made at each start without asking again (the admin password once, by Hearth Link itself) — hosts/hearth-link/src/net.rs: "pub fn net_device_up(&self) -> Result<(), String>"

  The owner, Dec 5 ("do it"): it ships inside Hearth Link's own Store update, not as a system part checked against the
  signed list (Hearth OS 1.18 only lets its built-in list of helpers be system parts). Board 2's step 1 was redrawn
  to say what happens instead.
- [x] The .hearth names (chris-hearth.hearth) answered on each of your devices — hosts/hearth-link/src/net.rs: "pub fn dns_answer(q: &[u8], find: &dyn Fn(&str) -> Option<Ipv4Addr>) -> Option<Vec<u8>>"
- [ ] Tried on the owner's own PCs, with its speed next to Tailscale's (needs testing on a device)

## Every board
- [x] Hearth network as its own section under Hearth, in both Settings apps, found by search (Mantel's page pictured by mantel-shots.yml with a stand-in Hearth Link, .github/mantel-shots-hearth-hearth-network-finish.txt) — hosts/linux/desktop/shell/settings-pages.js: "{ id: \"hnet\", icon: \"globe\", label: \"Hearth network\", landing: \"hearth-network\", group: \"hearth\" }"
- [x] The line under the title: what it is, over Hearth Link, no Tailscale, no router settings — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "It runs over Hearth Link: no Tailscale, no router settings."

## 1. Off
- [x] The switch, Off, "Turning it on asks for your admin password once" — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Off. Turning it on asks for your admin password once, to add the network to this {pc}"
- [x] What turning it on does: a name and an address for every PC of yours — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Every PC of yours gets a name and an address"
- [x] Only your own devices are on it (Mine; family and friends are not, nothing passed on) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Only your own devices are on it"
- [x] Your internet stays as it is — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Your internet stays as it is"
- [x] This PC never needs it to start (if it can't start, everything else works and the page says why) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "If it can't start, everything else works as before and this page says why"

## 2. Turning it on
- [x] "Turning on the Hearth network": three steps, about ten seconds, nothing restarts; Cancel — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Three steps, about ten seconds. Nothing restarts"
- [x] Step 1 your admin password (asked once: two small files only an administrator can change; never asked again) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "that only an administrator can change. You won't be asked again"
- [x] Step 2 adding the network to this PC (its own range only; internet, home network and DNS left as they are) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Its own address range only (10.77). Your internet, home network and DNS are left as they are"
- [x] Step 3 finding your devices (each PC with the network on answers by its .hearth name) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Each of your PCs that has the network on answers by its .hearth name"
- [x] The note: turn it on on your other PCs too (Your devices › pick a PC › Settings › Hearth network) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Turn it on on your other PCs too: Your devices › pick a PC › Settings › Hearth network."

## 3. On
- [x] The switch, On, this PC's .hearth name and its address — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "On · this {pc} is {host} · {addr}"
- [x] Your devices on it: each with its .hearth name, its address, Connected (direct or relay, how fast) or Asleep, Copy name — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "format!(\"Connected · {h}, {} ms\", m.round() as i64)"
- [x] What each PC offers over it (Files, Remote desktop, Home server) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "[(\"files\", \"Files\"), (\"remote\", \"Remote desktop\"), (\"homeServer\", \"Home server\")]"
- [x] A family member's PC: "not on your network", Not on it — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "A family member's PC: not on your network"
- [x] Open another PC's files (Hearth Files › Network shows each of your PCs by its .hearth name; CI picture files-19-network-hearth-names) — hosts/linux/desktop/shell/hearth_netshares.py: "'sub': ' · '.join(x for x in (d.get('hearth') or '', 'Online' if d.get('online') else 'Offline or asleep') if x),"
- [x] Check the network: asks each device, says which answer, how fast, direct or through a relay — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "run::spawn(call(\"net.check\", json!({})))"

## 4. It couldn't start
- [x] The line on top: it couldn't start, everything else works, the switch is still on and it tries again; Try again, Send logs — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Everything else works as before; your switch is still on and it tries again by itself."
- [x] "On, but not running right now" on the switch's own card — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "On, but not running right now"
- [x] What Hearth checked: Hearth Link running, the range, your devices; the step that failed with what to do (another network on 10.77: turn that one off, then Try again) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Another network on this {pc} already uses 10.77"
- [x] Turn the network off on this PC (its part taken off again; your other devices keep theirs) — hosts/hearth-ui/apps/settings/src/cats/hnet.rs: "Takes its part off this {pc} again. Your other devices keep theirs"

The owner, Dec 6 ("Leave it out"): "Use another range" was taken off board 4, which was redrawn. Changing the range
can come later as its own board.
