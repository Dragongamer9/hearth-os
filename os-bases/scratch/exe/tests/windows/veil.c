// Windows one can see through, one kind each time it's run: "half" all of it, "hole" where it's green, "disc" dot by dot as it says itself, "shape" only an ellipse of it.
#include <windows.h>
#include <stdio.h>
#include <string.h>
static const char *kind;
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_PAINT: {
        PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r; GetClientRect(h, &r);
        HBRUSH b = CreateSolidBrush(!strcmp(kind, "half") ? RGB(200, 0, 0) : RGB(0, 120, 200)); FillRect(d, &r, b); DeleteObject(b);
        if (!strcmp(kind, "hole")) { RECT q = {r.right / 4, r.bottom / 4, r.right * 3 / 4, r.bottom * 3 / 4}; b = CreateSolidBrush(RGB(0, 255, 0)); FillRect(d, &q, b); DeleteObject(b); }
        EndPaint(h, &p); return 0; }
    case WM_LBUTTONDOWN: printf("press %d %d\n", LOWORD(l), HIWORD(l)); return 0;
    case WM_CHAR: DestroyWindow(h); return 0;
    case WM_DESTROY: PostQuitMessage(7); return 0;
    }
    return DefWindowProcA(h, m, w, l);
}
int main(int n, char **a) {
    setvbuf(stdout, 0, _IONBF, 0); kind = n > 1 ? a[1] : "half"; int layered = strcmp(kind, "shape") != 0, titled = !strcmp(kind, "half"); char name[40]; snprintf(name, 40, "See-through %s", kind);
    WNDCLASSA c = {0}; c.lpfnWndProc = proc; c.hInstance = GetModuleHandleA(0); c.lpszClassName = "veil"; c.hCursor = LoadCursorA(0, IDC_ARROW); RegisterClassA(&c);
    HWND h = CreateWindowExA((layered ? WS_EX_LAYERED : 0) | WS_EX_APPWINDOW, "veil", name, titled ? WS_OVERLAPPEDWINDOW : WS_POPUP, 300, 200, 320, 240, 0, 0, c.hInstance, 0); if (!h) return 1;
    COLORREF k; BYTE v; DWORD f;
    if (layered) printf("before %d\n", GetLayeredWindowAttributes(h, &k, &v, &f));
    if (!strcmp(kind, "half")) printf("half %d\n", SetLayeredWindowAttributes(h, 0, 128, LWA_ALPHA));
    if (!strcmp(kind, "hole")) printf("hole %d\n", SetLayeredWindowAttributes(h, RGB(0, 255, 0), 0, LWA_COLORKEY));
    if (!strcmp(kind, "shape")) { HRGN r = CreateEllipticRgn(0, 0, 320, 240); printf("shape %d\n", SetWindowRgn(h, r, TRUE)); }
    if (!strcmp(kind, "disc")) {
        // a white disc, half there, that's there less and less toward its edge; nothing around it
        BITMAPINFO i = {{sizeof i.bmiHeader, 320, -240, 1, 32}}; DWORD *p; HDC d = CreateCompatibleDC(0); HBITMAP b = CreateDIBSection(d, &i, 0, (void **)&p, 0, 0); SelectObject(d, b);
        for (int y = 0; y < 240; y++) for (int x = 0; x < 320; x++) { int q = (x - 160) * (x - 160) + (y - 120) * (y - 120), s = q > 10000 ? 0 : q < 2500 ? 200 : 200 * (10000 - q) / 7500; p[y * 320 + x] = (DWORD)s << 24 | s << 16 | s << 8 | s; }
        SIZE z = {320, 240}; POINT o = {0, 0}, at = {300, 200}; BLENDFUNCTION t = {AC_SRC_OVER, 0, 255, AC_SRC_ALPHA}; printf("disc %d\n", UpdateLayeredWindow(h, 0, &at, &z, d, &o, 0, &t, ULW_ALPHA)); DeleteDC(d); DeleteObject(b);
        printf("and not both %d\n", GetLayeredWindowAttributes(h, &k, &v, &f));
    } else if (layered) { int g = GetLayeredWindowAttributes(h, &k, &v, &f); printf("after %d %lx %d %lu\n", g, k, v, f); }
    ShowWindow(h, SW_SHOW); MSG m; while (GetMessageA(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageA(&m); } return m.wParam;
}
