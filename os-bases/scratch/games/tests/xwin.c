/* A window for the build machine's picture of gamescope: Hearth's orange with a band of its shades, a blue square in the middle, a
   line of text. "xwin steam": it says it's Steam's big screen and asks gamescope to show it, the way Steam does (gamescope -e shows nothing before that), and
   something on it always moves, as on Steam's (gamescope only draws, and only takes its picture, when something changes).
   "xwin game": the same as a game Steam started and shows (the performance overlay is there over a game, not over Steam). */
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <string.h>
#include <unistd.h>
int main(int n, char **a) {
  Display *d = XOpenDisplay(NULL); if (!d) return 1;
  int s = DefaultScreen(d), w = DisplayWidth(d, s), h = DisplayHeight(d, s);
  Window x = XCreateSimpleWindow(d, RootWindow(d, s), 0, 0, w, h, 0, 0, 0xff6600);
  if (n > 1) {
    int game = !strcmp(a[1], "game"); unsigned long one = 1, steam = 769, app = game ? 4242 : steam, show[2] = { app, steam };
    if (!game) XChangeProperty(d, x, XInternAtom(d, "STEAM_BIGPICTURE", False), XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&one, 1);
    XChangeProperty(d, x, XInternAtom(d, "STEAM_GAME", False), XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&app, 1);
    XChangeProperty(d, RootWindow(d, s), XInternAtom(d, "GAMESCOPECTRL_BASELAYER_APPID", False), XA_CARDINAL, 32, PropModeReplace, (unsigned char *)show, game ? 2 : 1);
  }
  XStoreName(d, x, n > 1 && !strcmp(a[1], "game") ? "A game in gamescope" : "Hearth in gamescope"); XSelectInput(d, x, ExposureMask); XMapWindow(d, x);
  /* Drawn beside the window and put on it whole: gamescope drawing on the processor keeps the first picture of a window that only ever
     changes in a corner. */
  Pixmap b = XCreatePixmap(d, x, w, h, DefaultDepth(d, s)); GC g = XCreateGC(d, b, 0, NULL); XEvent e; const char *t = "HEARTH IN GAMESCOPE";
  for (int step = 0; ; step++) {
    if (n > 1) { while (XPending(d)) XNextEvent(d, &e); usleep(100000); } else XNextEvent(d, &e);
    XSetForeground(d, g, 0xff6600); XFillRectangle(d, b, g, 0, 0, w, h);
    for (int i = 0; i < 32; i++) { XSetForeground(d, g, (0xffUL - i * 6) << 16 | (0x66UL + i * 2) << 8 | i * 4UL); XFillRectangle(d, b, g, i * w / 32, h - h / 5, w / 32 + 1, h / 5); }
    XSetForeground(d, g, 0x0066ff); XFillRectangle(d, b, g, w / 2 - 100, h / 2 - 100, 200, 200); XSetForeground(d, g, 0xffffff); XDrawString(d, b, g, w / 2 - 60, h / 2, t, strlen(t));
    if (n > 1) { XSetForeground(d, g, step & 1 ? 0xffffff : 0x202020); XFillRectangle(d, b, g, w - 40, 20, 20, 20); }
    XCopyArea(d, b, x, g, 0, 0, w, h, 0, 0); XFlush(d);
  }
}
