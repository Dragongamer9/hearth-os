/* A window for the build machine's picture of gamescope: Hearth's orange, a blue square in the middle, a line of text. */
#include <X11/Xlib.h>
#include <string.h>
int main(void) {
  Display *d = XOpenDisplay(NULL); if (!d) return 1;
  int s = DefaultScreen(d), w = DisplayWidth(d, s), h = DisplayHeight(d, s);
  Window x = XCreateSimpleWindow(d, RootWindow(d, s), 0, 0, w, h, 0, 0, 0xff6600);
  XStoreName(d, x, "Hearth in gamescope"); XSelectInput(d, x, ExposureMask); XMapWindow(d, x);
  GC g = XCreateGC(d, x, 0, NULL); XEvent e; const char *t = "HEARTH IN GAMESCOPE";
  for (;;) { XNextEvent(d, &e); XSetForeground(d, g, 0x0066ff); XFillRectangle(d, x, g, w / 2 - 100, h / 2 - 100, 200, 200); XSetForeground(d, g, 0xffffff); XDrawString(d, x, g, w / 2 - 60, h / 2, t, strlen(t)); XFlush(d); }
}
