/* A window whose own picture (its wl_surface) is gone while a game's Vulkan picture still stands in for it: what gamescope
 * meets when a game or Steam makes its window anew and Xwayland's news arrives before the surface itself. gamescope then gave the
 * keyboard (or the pointer) to "no surface", and stopped with an assert: Game Mode fell over (seen on Dec 24, 2026).
 *   xnosurface pointer    the window has the pointer and the keyboard
 *   xnosurface keyboard   Steam's overlay is up over it (STEAM_OVERLAY, STEAM_INPUT_FOCUS 2): the overlay has the pointer,
 *                         the window under it the keyboard
 * Says "still here" and ends with 0 when gamescope is still running afterwards. Inside gamescope only. */
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wayland-client.h>

/* gamescope-xwayland.xml (gamescope's own protocol), the two requests of it, written out */
static const struct wl_interface *types[] = { &wl_surface_interface, NULL };
static const struct wl_message requests[] = { { "destroy", "", types + 1 }, { "override_window_content", "ou", types } };
static const struct wl_interface xwayland_interface = { "gamescope_xwayland", 1, 2, requests, 0, NULL };

static struct wl_compositor *compositor;
static struct wl_proxy *xwayland;
static void global(void *data, struct wl_registry *r, uint32_t name, const char *what, uint32_t version) {
  (void)data; (void)version;
  if (!strcmp(what, "wl_compositor")) compositor = wl_registry_bind(r, name, &wl_compositor_interface, 1);
  if (!strcmp(what, "gamescope_xwayland")) xwayland = wl_registry_bind(r, name, &xwayland_interface, 1);
}
static void gone(void *data, struct wl_registry *r, uint32_t name) { (void)data; (void)r; (void)name; }
static const struct wl_registry_listener listener = { global, gone };

static int lost(Display *d) { (void)d; puts("gamescope is gone"); fflush(stdout); _exit(1); }
static Window window(Display *d, const char *name, unsigned long colour) {
  int s = DefaultScreen(d);
  Window w = XCreateSimpleWindow(d, RootWindow(d, s), 0, 0, DisplayWidth(d, s), DisplayHeight(d, s), 0, 0, colour);
  XStoreName(d, w, name); return w;
}
static void number(Display *d, Window w, const char *name, unsigned long v) {
  XChangeProperty(d, w, XInternAtom(d, name, False), XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&v, 1);
}
/* the X server and gamescope both answered everything up to here */
static void settle(Display *d, struct wl_display *wl) {
  for (int i = 0; i < 20; i++) {
    XSync(d, False);
    if (wl_display_roundtrip(wl) < 0) { puts("gamescope is gone"); fflush(stdout); _exit(1); }
    usleep(100000);
  }
}

int main(int argc, char **argv) {
  int overlay = argc > 1 && !strcmp(argv[1], "keyboard");
  const char *socket = getenv("GAMESCOPE_WAYLAND_DISPLAY");
  Display *d = XOpenDisplay(NULL); struct wl_display *wl = socket ? wl_display_connect(socket) : NULL;
  if (!d || !wl) { puts("not inside gamescope"); return 2; }
  XSetIOErrorHandler(lost);
  struct wl_registry *r = wl_display_get_registry(wl);
  wl_registry_add_listener(r, &listener, NULL); wl_display_roundtrip(wl);
  if (!compositor || !xwayland) { puts("this gamescope has no gamescope_xwayland"); return 2; }

  Window w = window(d, "Hearth without a surface", 0xff6600); XMapWindow(d, w); settle(d, wl);
  if (overlay) {
    Window o = window(d, "Hearth over it", 0x0066ff);
    number(d, o, "STEAM_OVERLAY", 1); number(d, o, "STEAM_INPUT_FOCUS", 2); number(d, o, "_NET_WM_WINDOW_OPACITY", 0xffffffff);
    XMapRaised(d, o); settle(d, wl);
  }
  /* the picture that stands in for the window's own */
  struct wl_surface *s = wl_compositor_create_surface(compositor);
  wl_proxy_marshal(xwayland, 1, s, (uint32_t)w); settle(d, wl);
  /* and the window's own is one gamescope doesn't know (yet) */
  XEvent e; memset(&e, 0, sizeof e);
  e.xclient.type = ClientMessage; e.xclient.window = w; e.xclient.message_type = XInternAtom(d, "WL_SURFACE_ID", False);
  e.xclient.format = 32; e.xclient.data.l[0] = 0x00fffff0;
  XSendEvent(d, DefaultRootWindow(d), False, SubstructureRedirectMask | SubstructureNotifyMask, &e);
  settle(d, wl);
  /* a new window still comes up */
  Window after = window(d, "Hearth afterwards", 0x00aa44); XMapRaised(d, after); settle(d, wl);
  XWindowAttributes a;
  if (!XGetWindowAttributes(d, after, &a) || a.map_state != IsViewable) { puts("no new window comes up"); return 1; }
  puts("still here"); return 0;
}
