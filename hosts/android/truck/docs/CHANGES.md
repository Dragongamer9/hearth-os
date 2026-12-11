# Changes

## 1.18.2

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

## 1.18.1

The first Hearth Truck: gauges, the 3D truck with doors that open, trouble codes, trips and fuel, towing, upkeep,
the map and recordings, Find truck data (CAN box report and the OBD-II adapter), 11 Hearth OS looks, a home screen,
and updates from GitHub (Main and Test).
