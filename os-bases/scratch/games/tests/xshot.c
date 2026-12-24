/* A picture of a whole X display, for the build machine: xshot OUT_PPM */
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <stdio.h>
int main(int c, char **v) {
  Display *d = XOpenDisplay(NULL); if (!d || c < 2) return 1;
  int s = DefaultScreen(d), w = DisplayWidth(d, s), h = DisplayHeight(d, s);
  XImage *i = XGetImage(d, RootWindow(d, s), 0, 0, w, h, AllPlanes, ZPixmap); if (!i) return 1;
  FILE *f = fopen(v[1], "wb"); if (!f) return 1;
  fprintf(f, "P6 %d %d 255\n", w, h);
  for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) { unsigned long p = XGetPixel(i, x, y); fputc(p >> 16 & 255, f); fputc(p >> 8 & 255, f); fputc(p & 255, f); }
  fclose(f); return 0;
}
