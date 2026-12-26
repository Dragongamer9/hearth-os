/* Asks gamescope for a picture of everything it shows, the performance overlay too (type 3, full_composition, of its own
   gamescope-control.xml, or the type given): "gamescopectl screenshot" can only ask for the game's own. gamescope writes /tmp/gamescope.png and takes the
   property away again when it has; 0 when it did within ten seconds. */
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
int main(int n, char **v0) {
  Display *d = XOpenDisplay(NULL); if (!d) { puts("no X display"); return 1; }
  Atom a = XInternAtom(d, "GAMESCOPECTRL_REQUEST_SCREENSHOT", False); unsigned long all = n > 1 ? strtoul(v0[1], NULL, 10) : 3;
  XChangeProperty(d, DefaultRootWindow(d), a, XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&all, 1); XSync(d, False);
  for (int i = 0; i < 100; i++) {
    Atom t; int f; unsigned long items, more; unsigned char *v = NULL;
    usleep(100000); XGetWindowProperty(d, DefaultRootWindow(d), a, 0, 1, False, AnyPropertyType, &t, &f, &items, &more, &v); if (v) XFree(v);
    if (t == None) return 0;
  }
  puts("gamescope took no picture in ten seconds"); return 1;
}
