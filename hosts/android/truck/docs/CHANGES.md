# Changes

## 1.18.3

One button for both (test builds; the owner, Dec 24: the bottom bars and "open Shizuku" still showed up). The two are
one problem: the stereo turns its bars back on at every start, and Hearth Truck needs Shizuku to turn them off again.
Whenever Shizuku is running and that isn't set up yet, the home screen offers "Fix it for good": Shizuku starts by
itself from then on with no Wi-Fi, and the stereo's bars are off for good. Then restart the stereo once. Start Shizuku
now starts it right there once that's set up, and only opens the Shizuku app when that didn't work.

The stereo's two bottom bars off for good (test builds; the owner, Dec 19: "we need to disable the stock bottom bars
completely because they just keep coming back"). Settings › Other apps and our bar › The stereo's bottom bars now has
three choices: Showing, Off while our bar is up (the older way, with its safety check that brings them back when
Hearth Truck is gone for 2 minutes), and Off for good. Off for good has no safety check at all: nothing brings the
bars back by itself, not Hearth Truck closing, not an update, not a restart. The stereo turns its own setting back on
while it starts, so Hearth Truck turns it off again as soon as it can, and again whenever the screen goes off or the
stereo shuts down, so it's off at every power-on. It's offered once Hearth Truck is the home screen and its own bar is
over every app, so Home and our bar (Home, Back, Open apps) are always there. Only you bring them back: Settings ›
Bring the stock bars back, or the "Stock bars: off for good" switch in Quick settings. If Hearth Truck ever won't
open, the help line under the choice has the one adb command that brings them back.

Shizuku starts by itself with no Wi-Fi (test builds; the owner, Dec 19: "it can't start because there's no Wi-Fi").
Settings › Starting › Shizuku: starts by itself. Tap Set it up once while Shizuku is running: the stereo's own adb
then also listens on a port only the stereo itself can reach (127.0.0.1:5555), and Hearth Truck's own adb key is
allowed. Every time the stereo starts, Hearth Truck connects to it and runs Shizuku's own starter, so Shizuku is up a
few seconds later with no network at all, and the Maps card, the stereo's bars and the rest carry on. The row shows
the real state live, says in plain words what went wrong, and has Try again; Turn off undoes the setup. It tries a few
times after a start (now, then after 15 s, 45 s, 2 min and 5 min), each written once in Hearth Truck's log, then
stops. If the stereo doesn't keep its adb port, the older way still helps: Wireless debugging turned on as soon as
any Wi-Fi is joined (the OBD adapter's Wi-Fi counts), then Start in Shizuku is one tap. How it works and the one-time
taps: docs/SHIZUKU-BOOT.md. Uses dadb (mobile.dev, Apache-2.0) to talk to the stereo's adb.

## 1.18.2

Switch between Stock stereo, Maps and Music in one tap (test builds; the owner, Dec 12: "A, B, and C i like make a
switch for them in setting"): three ways, each with its own switch and picture in Settings › Look, on together if you
like. A (on when it comes): Stereo | Maps | Music on every bar, the one showing lit (a raised tab on the One bar, three
tall keys on the side rail, the first three Hard keys, three icons after Home in the Icon dock, beside what's playing
in Glass); on the main screen a tap changes the top card, over another app it brings that one up full screen. B: the
next and last one peek in at the card's edges, the dots become three named tabs, swipe in from an edge (the map's
middle still pans), Expand makes full pages with a slim gauge strip, and over a full-screen app pull tabs on the edges
lead to the others. C: one Swap key; a tap flips back to the last one (remembered after a restart), holding it brings
up three big wedges to slide onto. Without Shizuku, Stereo and Maps say "opens full screen" and open that way with our
bar on top, Music still plays in the card, and Settings › Look has the Start Shizuku button. Settings › Other apps and our bar has its own switch for each of A, B and C too (the same setting as Look's). The steering wheel's star
or Source key doing what Swap does is only an idea for now (nothing on the stereo is changed).

The stereo's own two bottom bars stay off (the owner, Dec 15: "the factory 2 bottom bars reappeared"). With "Turn off
the stereo's bars" on, a safety check turned the stereo's bars back on for its next start whenever Hearth Truck was
closed for 20 s, and that also happened when the truck was turned off (the stereo closes its apps) or Hearth Truck
updated. Now it only counts while the screen is on, and only after 2 minutes, so the stereo's bars come back only if
Hearth Truck really stops working. After an update, our bar comes straight back without opening Hearth Truck. The
"waiting for Shizuku" line in Hearth Truck's log is written once instead of every 30 s, so the log keeps what happened.

Theater's pages open quickly again (the owner, Dec 12, test 183: black, then super slow): a site that couldn't be listed
was read again in a hidden page every time Theater's home came back, and that page ran beside the one being watched.
Now no reading runs while a page is open, a site that failed waits an hour before Theater tries it by itself, the
page being watched comes first, and while it opens the viewer says "Opening <site>…" with how far it's got. With no
speed yet, Pause video while driving says it's checking the CAN box, OBD and GPS before it says the speed isn't read.
Still slow after that (3:55 pm, test 184): the 3D truck asked for a new picture 60 times a second forever and its page
was never let go, and a live Maps or Console card that went away kept its window drawing into nothing. Theater's pages
share that web page process and the screen, so they crawled. Now the 3D truck draws only when something changes and
is let go with its card, and a card that goes takes its window with it.

Theater (test builds; the owner, Dec 12: "Also need to include a version of our Theater in it as well"): add your
video sites and their shows and movies come up in rows (Continue with how far you got, Favorites, each site's own
rows, shelves and Search across your sites); a title's page; the site plays in Theater's viewer with the same ad and
pop-up blocker as Hearth TV. Pause video while driving (Settings › Theater, on when it comes): while the truck moves the
picture is covered and the sound keeps playing, and it comes back when you're parked; turning it off shows a one-time
note, and your choice stands. Open it from Apps, Quick settings, or the Theater card and tile on the Cards and Tiles
layouts.

Six more layouts, six more bars and Settings › Look (test builds; the owner, Dec 12: "that's fine, add them all"):
Tow & haul (the rig from above with every tire, transmission temperature huge, towing range at your towing mpg), Calm
(plain sentences on warm paper), Co-pilot (the driver's half and the passenger's half, with Find on the way that
sends a search to Google Maps), Tiles (widgets and app icons you move, resize, take off and add, on three pages),
Glass (the 3D truck as the hero) and Trail (compass, altitude and grade from the stereo's GPS). The bars: Hard keys
(with a volume knob you turn), Tab bar, Split corners, Icon dock, Glass (what's playing inside) and HVAC strip; each
works over other apps too. Settings › Look shows all 16 layouts and 12 bars as real pictures (NEW on the six), eight
accents and your own color, Dark / Light / Day & night, and the text size (A, A+, A++). Stock stereo sits right before
Maps on every new layout and bar. Only real readings: transmission temperature and oil pressure say "needs the OBD
adapter" when it isn't linked, the trailer's tires and lights say "No trailer sensors", and the trailer brake gain
says why it can't be set here.

The new look (test builds): Settings › Style and Quick settings pick the main screen's layout, the bar along the
bottom and the colors, each on its own, with live pictures; your own colors from a color wheel, swatches or a hex code
(the look you had stays as your colors). One bar for Home, Back, Apps, the truck's climate and the volume, and the
stereo's own two bars hide while Hearth Truck is in front. The climate page presses the truck's own climate buttons
and lights what's on. Quick settings: the switches, the volume, your PCs, and the rest one tap away. Darker at night
now really dims the screen after sunset.

Dec 11 fixes (test builds): Recents on every bar (and the bar over other apps) opens Hearth Truck's own Open apps
(switch to an app, close one; says why with a button when Shizuku is off), never Android's Recents, which brought the
stereo's two bars back. A Stock stereo card next to Maps (and a button on layouts without the slider, the Apps page)
opens the stereo's own home screen. Feet and Feet + windshield read the truck by GM's mode code. Hide the stereo's door
pop-up (Settings; on): turns the stereo's own door pop-up setting off, back as it was when turned off. Our bar over
every app is on (it sits just above the stereo's bars; asks for Display over other apps with one button). Hide the stereo's bars in every app (Settings, off until he turns it on; this stereo's shell is root): the bottom of the screen flashes once, and the stock bars come back by themselves when it's off, Display over other apps is lost, our bar isn't up, or Hearth Truck stops (a root watchdog). By hand: `setprop persist.sys.show_navigationbar 1; pkill -f com.android.systemui`. The stereo's
own 3D Silverado keeps its body (the hidden tap spots were hiding it) and Your truck says which model it shows.

Internet (Settings › Internet, and two switches in Quick settings): shows live which way the internet goes (Cloud SIM
or Wi-Fi), whether the cloud SIM is on, the stereo's Wi-Fi and Hearth Truck's own Wi-Fi. "Keep the cloud SIM on with
Wi-Fi": Hearth Truck joins the OBD adapter's Wi-Fi for itself (Find truck data › Join privately) and watches the SIM;
on this stereo the SIM still stops whenever Wi-Fi is on (being worked on), so after a minute without internet Hearth
Truck lets go of that Wi-Fi and starts the SIM again, and says so with a button.
"Switch back to the cloud SIM when Wi-Fi drops": when a Wi-Fi with internet drops, the cloud SIM is started again at
once through its own service (never GlocalMe's Start button, which turns Wi-Fi off). Both on; remembered as you leave
them. (Needs testing on the truck.)

OBD adapter and cloud SIM together (Settings › Internet, and Quick settings; off until you turn it on): Android's Wi-Fi
goes off (the cloud SIM stops whenever the stereo is on Wi-Fi) and Hearth Truck joins your OBD adapter's Wi-Fi on its
own link through Shizuku's root shell, so only the adapter's addresses go over Wi-Fi and everything else (music, maps)
over the cloud SIM. Tried on the truck Dec 11: the adapter answered with the SIM up. Turning it off, or turning
Android's Wi-Fi on, puts everything back as it was. (Needs testing in the app on the truck.)

Hearth Stream: your PCs on the truck's screen through Hearth Link (Laptop › Hearth Stream: pair with a code, Play or
Wake), and PC Remote Play's My PCs › Your truck sends a PC here. Touch is the PC's mouse (tap, drag, hold to
right-click, two fingers to scroll); ⋯ opens the menu.

Fueling up (test builds): a one-tap Fueling up button on the main screen in every layout. Tap it at the pump: it keeps
the fuel level (live from the OBD adapter, or the last level saved, with its time), the miles and where, on disk, so
the stereo powering off at the pump loses nothing. Tap Done fueling, or just drive off (or let the level settle): the
gallons are worked out from the level before and after and your tank, the fill-up is saved, and a sheet asks the price
(total or per gallon). No fuel reading: it says why and you type the gallons. The tank size can be changed in
Settings › Your truck. The last fuel level is saved too, so a fill-up made while the stereo was off is still spotted
by itself, and the two never save the same fill-up. (Needs testing on the truck.)


Dec 12 fixes (test builds): The Stock stereo card opens your truck's own Chevy screen (the stereo's Console app, its
home, music and phone bar), and it sits right before Maps on every layout: first in the slider (Drive, Rugged; it still
opens on Maps), a Stock stereo strip on the map's left (Cockpit, Cards, Orbit, Rail, Lanes, Outrun), first in Map
first's buttons; Night keeps it in its top line. Maps without Shizuku: the card says Maps needs Shizuku to sit inside
Hearth Truck, with Open full screen, Beside and Start Shizuku, and the map fills itself in the moment Shizuku starts (no
restart); the stock bars and the door pop-up wait for Shizuku however long it takes. Settings › Starting › "Start Shizuku
when the truck starts" (off until you turn it on; your tap allows it once): Wireless debugging comes on by itself when
the truck starts, so starting Shizuku is one tap on Start (this stereo's Shizuku only starts itself on rooted phones). Small map cards
(Cockpit) no longer put a button on the map's words. Links open Settings at their own row and light it for a moment (Set
the tank size, Internet, Updates, Send logs, Warnings; a long press on a Quick settings switch). (Needs testing on the
truck.)

Dec 12 morning, round 2 (test builds): Our bar is the stereo's bottom bar now: it comes up by itself at power-on
(without opening Hearth Truck) and stays when Hearth Truck is swiped away; turning it off while the stereo's bars are
off first turns those back on, so there's never no bar. "Turn off the stereo's bars": if anything turns the stereo's
setting back on, Hearth Truck turns it off again and notes it; the safety watchdog now only steps in when Hearth Truck
itself is gone. Settings › Other apps and our bar › Full screen: apps use the whole screen, Hide on our bar folds it
away (and it folds by itself while an app is full screen); a swipe up from the bottom edge brings it back. Your Chevy
screen is live inside the Stock stereo card (touch it in place, Expand, Full app) and on every bar (a Stock key, and
holding Home); if Android won't open it, Hearth Truck opens it through Shizuku. The OBD link connects again by itself
when it drops (fuel and the battery come back), and the battery comes from the adapter when the engine doesn't say.
(Needs testing on the truck.)

Dec 12 late morning (test builds): Settings › Other apps and our bar › Above our bar: other apps stop at our bar's
edge (a display cutout where the bar is, drawn for the way the screen is turned, so it lands on the edge you see;
full-screen apps still use the whole screen); tap it again or pick Full screen to take it away. It follows the bar you
pick and its size, and the Side bar can sit on the left or the right (Settings › Look, with the picture), the cutout
moving with it. Hearth Truck itself always uses the whole screen. (Needs testing on the truck.)

Dec 12 noon (test builds): Above our bar keeps exactly the bar's strip on the bar's edge (the first try squeezed
everything into the left half; Android's answer is now read back and anything else is taken off at once, and it never
leaves apps less than 70 % of the screen). Bottom space and Side space sliders set how much room apps leave for our bar
(the bar's own size to start with). Hearth Truck itself always uses the whole screen. "Turn off the stereo's bars" has a
Put them back button instead of a typed command. The Chevy screen fills its card (the Console's own title is above the
card's edge). Theater takes Laptop & Xbox's place on the main screen (Continue with the last show, or Shows & sites);
Laptop & Xbox is in Apps. (Needs testing on the truck.)

Dec 12 afternoon, safety (test builds): after the traction-control and StabiliTrak lights came on twice, the OBD link
is careful with the truck. It uses the truck's own protocol (no search that tries other bus speeds), never restarts the
adapter on a reconnect, never sends a command while the adapter is still answering the last one (a cut-off command can
reach the truck as a different one), never sends an empty line (an adapter repeats its last command on one), and only
listens to the bus if the adapter can do it silently. Only plain reads go to the truck; clearing codes still needs your
two taps. After a drop it tries again after 15 s, 1 min and 5 min, then waits for you. Settings › Truck data › Pause
OBD sends nothing at all to the adapter; so does OBD + cloud SIM off. (Needs testing on the truck.)
## 1.18.1

The first Hearth Truck: gauges, the 3D truck with doors that open, trouble codes, trips and fuel, towing, upkeep,
the map and recordings, Find truck data (CAN box report and the OBD-II adapter), 11 Hearth OS looks, a home screen,
and updates from GitHub (Main and Test).
