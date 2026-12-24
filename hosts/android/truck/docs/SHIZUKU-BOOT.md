# Shizuku when the stereo starts, with no Wi-Fi

The owner, Dec 19, 2026: "we need to find a way to have Shizuku start automatically or something, but it can't start
because there's no Wi-Fi."

## Why it didn't start by itself

Hearth Truck does its stereo-level work (Maps inside the card, the stereo's bars, the door pop-up) through Shizuku.
The stereo's Shizuku (13.6.0, the official build) only starts by itself on rooted phones, and this stereo has no `su`
for apps. Its adb shell is root, but Shizuku's usual way in is Wireless debugging, which Android only turns on while a
Wi-Fi network is joined. In the truck there's usually none (the internet comes from the cloud SIM).

## How it starts now (code: `src/main/java/dev/hearthos/truck/data/ShizukuStart.kt`)

adb can also listen on a plain port. Android's adb daemon reads `persist.adb.tcp.port` each time it starts and then
listens on that port as well as USB. Hearth Truck reaches that port at 127.0.0.1, inside the stereo itself, so no
network is needed.

1. **Set it up** (Settings › Starting › Shizuku: starts by itself; once, while Shizuku is running). Through Shizuku's
   root shell: USB debugging on (`adb_enabled 1`), `setprop persist.adb.tcp.port 5555`, Hearth Truck's own adb key
   (made in the app's no-backup folder, never logged) added to the stereo's allowed keys `/data/misc/adb/adb_keys`
   (what ticking "Always allow" does), and a firewall rule so port 5555 answers only the stereo itself
   (`iptables -I INPUT -p tcp --dport 5555 ! -i lo -j DROP`, IPv6 too).
2. **Every start** (`TruckApp` → `ShizukuStart.atBoot`, 8 s after Hearth Truck starts): if Shizuku isn't running,
   Hearth Truck connects to 127.0.0.1:5555 with its key (dadb by mobile.dev, Apache-2.0), puts the firewall rule back
   (the stereo drops it at a restart), and runs Shizuku's own starter: `<Shizuku's native library folder>/libshizuku.so`
   (the command Shizuku shows for adb; its older `start.sh` as the fallback). Shizuku's server starts as root and hands
   Hearth Truck its binder; everything waiting for Shizuku carries on.
3. **Tries**: now, then after 15 s, 45 s, 2 min and 5 min, then it stops; each try is one line in Hearth Truck's log
   ("shizuku start (at start, try N, …): …"). Nothing runs while Shizuku is up. Try again in Settings runs one more.
   If adb itself was switched off, Hearth Truck turns it back on (write secure settings) and the next try connects.
4. **Fallback** (Settings › Starting › Or: Wireless debugging when a Wi-Fi is joined; the older switch): if the port
   stays shut after two tries, or starting with no Wi-Fi isn't set up, Wireless debugging is turned on as soon as any
   Wi-Fi is joined (the OBD adapter's network has no internet but counts). The official Shizuku then still needs one
   tap on Start. The cloud SIM is left alone.

**Turn off** undoes it: the port setting is cleared, Hearth Truck's key is taken out of the allowed keys and deleted.

## What the row says (live, every 3 s while Settings is open)

| State | Words | Button |
|---|---|---|
| Shizuku not on the stereo | Get it, start it once, then come back | Get Shizuku |
| Running, set up | On: starts by itself whenever the stereo starts, with no Wi-Fi | Turn off |
| Running, not set up | Set it up once | Set it up |
| Running, Hearth Truck not allowed in Shizuku | hasn't allowed Hearth Truck yet | Allow it |
| Not running, not set up | start it in Shizuku once (with Wireless debugging), then Set it up | Open Shizuku |
| Not running, set up, a try failed | what went wrong in plain words | Try again, Turn off |

## The owner's one-time taps on the stereo

1. Join any Wi-Fi once (his phone's hotspot) and start Shizuku in the Shizuku app as before.
2. Open Hearth Truck's home screen and tap **Fix it for good** (`FixForGood.kt`: this and the bars off for good in one
   tap; Settings › Starting › Shizuku: starts by itself › Set it up does only this part).
3. Restart the stereo once. If it asks "Allow USB debugging?", tick **Always allow from this computer** and tap
   **Allow** (only if the key couldn't be added in step 2).
4. Settings should now say "On: Shizuku is running, and it starts by itself …". From then on no Wi-Fi is needed.

## Not known yet (needs testing on the stereo)

- Whether this firmware keeps `persist.adb.tcp.port` across a restart (it resets `persist.sys.show_navigationbar`
  while it starts). If it doesn't, the row says the stereo's adb isn't answering, and the Wi-Fi fallback is the way.
- Whether its adb daemon runs with USB debugging on while the USB port is in host mode.
- Whether the root shell may write `/data/misc/adb/adb_keys` (if not, the one "Always allow" tap covers it).
- Whether this stereo's adb asks for keys at all (`ro.adb.secure`). If it doesn't, any app on the stereo could reach
  the root shell on 127.0.0.1:5555 while it's set up (the firewall keeps everything off the stereo out). Turn off
  closes that.
