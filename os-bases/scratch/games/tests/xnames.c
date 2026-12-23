/* The names of every window on an X display, one a line (the build machine's test looks for Steam's sign-in window). */
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <stdio.h>
static int quiet(Display *d, XErrorEvent *e) { (void)d; (void)e; return 0; }
static void walk(Display *d, Window w) {
  Window r, p, *k = NULL; unsigned n = 0; XTextProperty t; XWindowAttributes a;
  if (XGetWMName(d, w, &t) && t.value) { if (XGetWindowAttributes(d, w, &a)) printf("%dx%d %s %s\n", a.width, a.height, a.map_state == IsViewable ? "shown" : "hidden", t.value); XFree(t.value); }
  if (XQueryTree(d, w, &r, &p, &k, &n)) { for (unsigned i = 0; i < n; i++) walk(d, k[i]); if (k) XFree(k); }
}
int main(void) { Display *d = XOpenDisplay(NULL); if (!d) { puts("no X display"); return 1; } XSetErrorHandler(quiet); walk(d, DefaultRootWindow(d)); XCloseDisplay(d); return 0; }
