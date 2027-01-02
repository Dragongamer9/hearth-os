// A picture out of memory (4 bytes each dot: red, green, blue, and one not looked at) as a .png, without squeezing it; and how tests say what's wrong.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static int wrong;
#define IS(what, ...) do { if (!(what)) { wrong++; printf("WRONG (%s:%d): %s ", __FILE__, __LINE__, #what); printf("" __VA_ARGS__); printf("\n"); fflush(stdout); } } while (0)
#define MUST(what, ...) do { if (!(what)) { printf("STOPPED (%s:%d): %s ", __FILE__, __LINE__, #what); printf("" __VA_ARGS__); printf("\n"); fflush(stdout); exit(1); } } while (0)

static unsigned crc_of(const unsigned char *p, size_t n) { unsigned c = ~0u; for (size_t i = 0; i < n; i++) { c ^= p[i]; for (int k = 0; k < 8; k++) c = c >> 1 ^ (c & 1 ? 0xedb88320u : 0); } return ~c; }
static void big(unsigned char *p, unsigned v) { p[0] = v >> 24; p[1] = v >> 16; p[2] = v >> 8; p[3] = v; }
static void chunk(FILE *f, const char *kind, const unsigned char *p, unsigned n) {
    unsigned char *b = (unsigned char *)malloc(n + 12);
    big(b, n); memcpy(b + 4, kind, 4); if (n) memcpy(b + 8, p, n); big(b + 8 + n, crc_of(b + 4, n + 4));
    fwrite(b, 1, n + 12, f); free(b);
}
static void picture(const char *name, const unsigned char *p, int w, int h, int pitch, int blue_first) {
    FILE *f = fopen(name, "wb");
    MUST(f, "%s", name);
    unsigned char head[13] = {0}; big(head, w); big(head + 4, h); head[8] = 8; head[9] = 2;
    unsigned line = w * 3 + 1, a = 1, b = 0, at = 2;
    unsigned char *z = (unsigned char *)malloc((line + 5) * h + 6);
    z[0] = 0x78; z[1] = 1;
    for (int y = 0; y < h; y++) {
        z[at++] = y == h - 1; z[at++] = line; z[at++] = line >> 8; z[at++] = ~line; z[at++] = ~line >> 8;
        unsigned from = at; z[at++] = 0;
        for (int x = 0; x < w; x++) { const unsigned char *q = p + y * pitch + x * 4; z[at++] = q[blue_first ? 2 : 0]; z[at++] = q[1]; z[at++] = q[blue_first ? 0 : 2]; }
        for (unsigned i = from; i < at; i++) { a = (a + z[i]) % 65521; b = (b + a) % 65521; }
    }
    big(z + at, b << 16 | a);
    fwrite("\x89PNG\r\n\x1a\n", 1, 8, f); chunk(f, "IHDR", head, 13); chunk(f, "IDAT", z, at + 4); chunk(f, "IEND", 0, 0);
    fclose(f); free(z);
}
// What every test here draws: red at the top, green at the bottom right, blue at the bottom left, on dark grey. Near a corner its color is the most.
static void triangle_is_right(const unsigned char *p, int w, int h, int pitch, int blue_first) {
    #define DOT(x, y, c) (p[(y) * pitch + (x) * 4 + (blue_first ? 2 - (c) : (c))])
    for (int i = 0; i < 4; i++) { int x = i & 1 ? w - 3 : 2, y = i & 2 ? h - 3 : 2; for (int c = 0; c < 3; c++) IS(abs(DOT(x, y, c) - 51) < 2, "corner %d color %d is %d", i, c, DOT(x, y, c)); }
    int at[3][2] = {{w / 2, h * 30 / 100}, {w * 70 / 100, h * 72 / 100}, {w * 30 / 100, h * 72 / 100}};
    for (int i = 0; i < 3; i++) for (int c = 0; c < 3; c++) { int v = DOT(at[i][0], at[i][1], c); IS(c == i ? v > 150 : v < 90, "near corner %d color %d is %d", i, c, v); }
    int m[3]; for (int c = 0; c < 3; c++) { m[c] = DOT(w / 2, h * 58 / 100, c); IS(m[c] > 50 && m[c] < 130, "in the middle color %d is %d", c, m[c]); }
}
