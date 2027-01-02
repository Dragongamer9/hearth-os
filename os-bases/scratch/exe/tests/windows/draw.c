// Draws with GDI in memory and checks single dots of it; then shows it all in a window (for a picture) until it's closed.
#include <windows.h>
#include <stdio.h>
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
#define RED RGB(255, 0, 0)
#define BLUE RGB(0, 0, 255)
#define WHITE RGB(255, 255, 255)
static HBITMAP star; static HDC stard;

static void checks(void) {
    HDC d = CreateCompatibleDC(0); BITMAPINFO bi = {{sizeof(BITMAPINFOHEADER), 100, -80, 1, 32, BI_RGB}}; DWORD *px; HBITMAP b = CreateDIBSection(d, &bi, DIB_RGB_COLORS, (void **)&px, 0, 0); CHECK(b && px);
    HGDIOBJ old = SelectObject(d, b); CHECK(old); PatBlt(d, 0, 0, 100, 80, WHITENESS); CHECK((px[0] & 0xffffff) == 0xffffff);
    HBRUSH r = CreateSolidBrush(RED); HPEN p = CreatePen(PS_SOLID, 1, BLUE); SelectObject(d, r); SelectObject(d, p);
    Rectangle(d, 10, 10, 30, 25); CHECK(GetPixel(d, 10, 10) == BLUE && GetPixel(d, 29, 24) == BLUE && GetPixel(d, 11, 11) == RED && GetPixel(d, 30, 25) == WHITE && GetPixel(d, 9, 9) == WHITE);
    CHECK((px[12 * 100 + 12] & 0xffffff) == 0xff0000);
    MoveToEx(d, 40, 5, 0); LineTo(d, 50, 5); CHECK(GetPixel(d, 40, 5) == BLUE && GetPixel(d, 49, 5) == BLUE && GetPixel(d, 50, 5) == WHITE);
    Ellipse(d, 40, 20, 80, 60); CHECK(GetPixel(d, 60, 40) == RED && GetPixel(d, 41, 21) == WHITE);
    POINT t[3] = {{5, 70}, {25, 40}, {35, 75}}; Polygon(d, t, 3); CHECK(GetPixel(d, 22, 62) == RED && GetPixel(d, 5, 70) == BLUE);
    SetPixel(d, 90, 70, RGB(1, 2, 3)); CHECK(GetPixel(d, 90, 70) == RGB(1, 2, 3)); CHECK(GetPixel(d, 200, 0) == CLR_INVALID);
    IntersectClipRect(d, 0, 0, 50, 80); RECT all = {0, 0, 100, 80}, c; FillRect(d, &all, (HBRUSH)GetStockObject(BLACK_BRUSH)); CHECK(GetPixel(d, 49, 0) == 0); SelectClipRgn(d, 0); CHECK(GetPixel(d, 50, 0) == WHITE && GetClipBox(d, &c) == SIMPLEREGION && c.right == 100);
    SetROP2(d, R2_XORPEN); int before = GetPixel(d, 60, 2); MoveToEx(d, 55, 2, 0); LineTo(d, 65, 2); CHECK(GetPixel(d, 60, 2) == (COLORREF)(before ^ BLUE)); MoveToEx(d, 55, 2, 0); LineTo(d, 65, 2); CHECK((int)GetPixel(d, 60, 2) == before); SetROP2(d, R2_COPYPEN);
    // one picture into another, also black and white ones
    HDC e = CreateCompatibleDC(d); HBITMAP g = CreateCompatibleBitmap(d, 20, 20); SelectObject(e, g); BitBlt(e, 0, 0, 20, 20, d, 55, 30, SRCCOPY); CHECK(GetPixel(e, 5, 10) == RED);
    HDC m = CreateCompatibleDC(0); HBITMAP mono = CreateBitmap(8, 2, 1, 1, "\xf0\x00\x0f\x00"); SelectObject(m, mono); SetTextColor(d, RED); SetBkColor(d, BLUE); BitBlt(d, 0, 0, 8, 2, m, 0, 0, SRCCOPY); CHECK(GetPixel(d, 0, 0) == BLUE && GetPixel(d, 7, 0) == RED && GetPixel(d, 0, 1) == RED);
    StretchBlt(d, 0, 0, 40, 40, e, 5, 10, 2, 2, SRCCOPY); CHECK(GetPixel(d, 39, 39) == RED);
    BITMAP info; CHECK(GetObjectA(b, sizeof info, &info) == sizeof info && info.bmWidth == 100 && info.bmHeight == 80 && info.bmBits == px);
    // letters: what's measured is what's drawn
    HFONT f = CreateFontA(-20, 0, 0, 0, FW_BOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0, "Segoe UI"); SelectObject(d, f); TEXTMETRICA tm; CHECK(GetTextMetricsA(d, &tm) && tm.tmHeight == tm.tmAscent + tm.tmDescent && tm.tmAscent > 12 && tm.tmWeight == FW_BOLD);
    SIZE s, s2; GetTextExtentPoint32A(d, "Hello", 5, &s); GetTextExtentPoint32W(d, L"Hello", 5, &s2); CHECK(s.cx == s2.cx && s.cy == tm.tmHeight && s.cx > 30 && s.cx < 90);
    PatBlt(d, 0, 0, 100, 80, WHITENESS); SetTextColor(d, 0); SetBkColor(d, WHITE); TextOutA(d, 5, 10, "Hello", 5); int l = 100, rr = -1, tt = 80, bb = -1; for (int y = 0; y < 80; y++) for (int x = 0; x < 100; x++) if ((px[y * 100 + x] & 0xff) < 128) { if (x < l) l = x; if (x > rr) rr = x; if (y < tt) tt = y; if (y > bb) bb = y; }
    CHECK(l >= 5 && l < 9 && rr < 5 + s.cx && rr > s.cx - 6 && tt >= 10 && bb < 10 + tm.tmAscent + 1);
    RECT q = {0, 0, 60, 0}; int h = DrawTextA(d, "some words that are too long", -1, &q, DT_WORDBREAK | DT_CALCRECT); CHECK(h > tm.tmHeight * 2 && q.bottom == h && q.right <= 100);
    // regions
    HRGN a = CreateRectRgn(0, 0, 10, 10), z = CreateRectRgn(5, 5, 15, 15); CHECK(CombineRgn(a, a, z, RGN_OR) == COMPLEXREGION && PtInRegion(a, 12, 12) && !PtInRegion(a, 12, 2)); CHECK(CombineRgn(a, a, z, RGN_DIFF) != ERROR && !PtInRegion(a, 7, 7));
    // see-through
    BLENDFUNCTION bf = {AC_SRC_OVER, 0, 128, 0}; PatBlt(d, 0, 0, 100, 80, WHITENESS); PatBlt(e, 0, 0, 20, 20, BLACKNESS); CHECK(AlphaBlend(d, 0, 0, 20, 20, e, 0, 0, 20, 20, bf)); int v = GetRValue(GetPixel(d, 5, 5)); CHECK(v > 120 && v < 135);
    SelectObject(d, old); DeleteObject(b); DeleteDC(d); DeleteDC(e); DeleteDC(m);
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_DESTROY) { PostQuitMessage(0); return 0; }
    if (m != WM_PAINT) return DefWindowProcA(h, m, a, b);
    PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r;
    COLORREF cs[6] = {RGB(214, 69, 65), RGB(247, 150, 40), RGB(250, 205, 60), RGB(70, 170, 90), RGB(50, 120, 200), RGB(130, 80, 170)};
    for (int i = 0; i < 6; i++) { HBRUSH br = CreateSolidBrush(cs[i]); SetRect(&r, 20 + i * 62, 20, 76 + i * 62, 60); FillRect(d, &r, br); DeleteObject(br); }
    for (int i = 0; i < 6; i++) { HBRUSH br = CreateHatchBrush(i, cs[i]); HGDIOBJ o = SelectObject(d, br); Rectangle(d, 20 + i * 62, 70, 76 + i * 62, 110); SelectObject(d, o); DeleteObject(br); }
    for (int i = 0; i < 5; i++) { HPEN n = CreatePen(i, 1, 0); HGDIOBJ o = SelectObject(d, n); MoveToEx(d, 20, 124 + i * 8, 0); LineTo(d, 200, 124 + i * 8); SelectObject(d, o); DeleteObject(n); }
    for (int i = 1; i < 6; i++) { HPEN n = CreatePen(PS_SOLID, i * 2, cs[i]); HGDIOBJ o = SelectObject(d, n); MoveToEx(d, 220, 114 + i * 10, 0); LineTo(d, 380, 118 + i * 9); SelectObject(d, o); DeleteObject(n); }
    HBRUSH y = CreateSolidBrush(cs[2]); HPEN n = CreatePen(PS_SOLID, 3, cs[4]); SelectObject(d, y); SelectObject(d, n);
    Ellipse(d, 20, 180, 110, 250); RoundRect(d, 125, 180, 215, 250, 24, 24); Pie(d, 230, 180, 310, 250, 310, 215, 270, 180); Arc(d, 320, 180, 390, 250, 320, 215, 390, 215); POINT s[5] = {{60, 265}, {85, 335}, {25, 292}, {95, 292}, {35, 335}}; SetPolyFillMode(d, WINDING); Polygon(d, s, 5); POINT bz[4] = {{120, 330}, {160, 240}, {220, 380}, {270, 280}}; PolyBezier(d, bz, 4);
    SetBkMode(d, TRANSPARENT); int ty = 20; const char *fs[6] = {"Segoe UI", "Arial", "Times New Roman", "Courier New", "Tahoma", "Consolas"};
    for (int i = 0; i < 6; i++) { HFONT f = CreateFontA(-14 - i * 2, 0, 0, 0, i == 1 ? FW_BOLD : FW_NORMAL, i == 2, i == 4, 0, DEFAULT_CHARSET, 0, 0, 0, 0, fs[i]); HGDIOBJ o = SelectObject(d, f); char t[60]; sprintf(t, "%s, sharp", fs[i]); TextOutA(d, 410, ty, t, strlen(t)); TEXTMETRICA tm; GetTextMetricsA(d, &tm); ty += tm.tmHeight + 6; SelectObject(d, o); DeleteObject(f); }
    HFONT f = CreateFontA(-18, 0, 300, 300, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0, "Segoe UI"); SelectObject(d, f); SetTextColor(d, cs[0]); TextOutA(d, 420, 290, "Turned text", 11);
    TRIVERTEX g[2] = {{300, 280, 0xf700, 0x6300, 0x0c00, 0}, {400, 335, 0x1000, 0x2000, 0x6000, 0}}; GRADIENT_RECT gr = {0, 1}; GradientFill(d, g, 2, &gr, 1, GRADIENT_FILL_RECT_H);
    DrawIcon(d, 560, 260, LoadIconA(0, IDI_ERROR)); DrawIcon(d, 600, 260, LoadIconA(0, IDI_WARNING)); DrawIcon(d, 560, 300, LoadIconA(0, IDI_QUESTION)); DrawIcon(d, 600, 300, LoadIconA(0, IDI_INFORMATION));
    EndPaint(h, &p); return 0;
}
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); checks(); printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    WNDCLASSA c = {0}; c.lpfnWndProc = proc; c.lpszClassName = "draw"; c.hbrBackground = (HBRUSH)GetStockObject(WHITE_BRUSH); c.hCursor = LoadCursorA(0, IDC_ARROW); RegisterClassA(&c);
    RECT w = {0, 0, 660, 350}; AdjustWindowRect(&w, WS_OVERLAPPEDWINDOW, FALSE); HWND h = CreateWindowA("draw", "Drawing", WS_OVERLAPPEDWINDOW | WS_VISIBLE, CW_USEDEFAULT, 0, w.right - w.left, w.bottom - w.top, 0, 0, 0, 0);
    MSG m; while (GetMessageA(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageA(&m); } return wrong ? 1 : 0;
}
