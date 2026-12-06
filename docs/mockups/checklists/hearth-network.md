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
- [ ] The network's device made at each sign-in without asking again (a system part from the Store, the admin password once)

  Built Dec 5 and waiting on the owner's word about the wording (hosts/hearth-link/src/net.rs, "Setting it up, once"):
  it ships inside Hearth Link's own Store update. The password once puts hearth-net-setup (root's, in
  /var/lib/hearth/net) and one polkit rule in place; after that Hearth Link has the device made by itself. It is not
  a system part checked against the signed list: Hearth OS 1.18 only lets its built-in list of helpers be system
  parts, and adding one needs a Hearth OS release. Board 2's step 1 says "checked against its signed list", so that
  line stays open until he picks: change the words, or wait for a release that adds the helper to the list.
- [x] The .hearth names (chris-hearth.hearth) answered on each of your devices — hosts/hearth-link/src/net.rs: "pub fn dns_answer(q: &[u8], find: &dyn Fn(&str) -> Option<Ipv4Addr>) -> Option<Vec<u8>>"
- [ ] Tried on the owner's own PCs, with its speed next to Tailscale's

## Every board
- [ ] Hearth network as its own section under Hearth, in both Settings apps, found by search
- [ ] The line under the title: what it is, over Hearth Link, no Tailscale, no router settings

## 1. Off
- [ ] The switch, Off, "Turning it on asks for your admin password once"
- [ ] What turning it on does: a name and an address for every PC of yours
- [ ] Only your own devices are on it (Mine; family and friends are not, nothing passed on)
- [ ] Your internet stays as it is
- [ ] This PC never needs it to start (if it can't start, everything else works and the page says why)

## 2. Turning it on
- [ ] "Turning on the Hearth network": three steps, about ten seconds, nothing restarts; Cancel
- [ ] Step 1 your admin password (asked once; the part from the Hearth Store, checked against its signed list)
- [ ] Step 2 adding the network to this PC (its own range only; internet, home network and DNS left as they are)
- [ ] Step 3 finding your devices (each PC with the network on answers by its .hearth name)
- [ ] The note: turn it on on your other PCs too (Your devices › pick a PC › Settings › Hearth network)

## 3. On
- [ ] The switch, On, this PC's .hearth name and its address
- [ ] Your devices on it: each with its .hearth name, its address, Connected (direct or relay, how fast) or Asleep, Copy name
- [ ] What each PC offers over it (Files, Remote desktop, Home server)
- [ ] A family member's PC: "not on your network", Not on it
- [ ] Open another PC's files (Hearth Files › Network shows each of your PCs by its .hearth name)
- [ ] Check the network: asks each device, says which answer, how fast, direct or through a relay

## 4. It couldn't start
- [ ] The line on top: it couldn't start, everything else works, the switch is still on and it tries again; Try again, Send logs
- [ ] "On, but not running right now" on the switch's own card
- [ ] What Hearth checked: Hearth Link running, the range, your devices; the step that failed with what to do
- [ ] Use another range (Hearth picks a free one and tells your other devices; the .hearth names stay)
- [ ] Turn the network off on this PC (its part taken off again; your other devices keep theirs)
