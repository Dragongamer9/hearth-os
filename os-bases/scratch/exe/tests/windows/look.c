// Looking around with the mouse, each way games do it: raw input with the mouse kept in the window, back to the middle each time, DirectInput alone, raw
// input and nothing else; and a cursor that's seen but kept in a box. g: begin, f: let go, p: put it somewhere.
#define COBJMACROS
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <windowsx.h>
#include <dinput.h>
#include <stdio.h>
static int over, on, mid, said[2]; static LONG x, y, buttons; static char way[16]; static HWND win; static IDirectInputDevice8W *d; static int legacy;
#define CHECK(c) do { if (!(c)) printf("WRONG line %d: %s (%lu)\n", __LINE__, #c, GetLastError()); } while (0)
static POINT middle(void) { RECT r; GetClientRect(win, &r); POINT p = { r.right / 2, r.bottom / 2 }; ClientToScreen(win, &p); return p; }
static void listen(DWORD flags) { RAWINPUTDEVICE r = { 1, 2, flags, flags & RIDEV_REMOVE ? 0 : win }; CHECK(RegisterRawInputDevices(&r, 1, sizeof r)); }
static void begin(void) {
    RECT r; POINT a; x = y = 0; on = 1; GetClientRect(win, &r); MapWindowPoints(win, 0, (POINT *)&r, 2);
    if (!strcmp(way, "box")) { RECT b = { r.left + 100, r.top + 100, r.left + 300, r.top + 200 }, c; CHECK(ClipCursor(&b)); CHECK(GetClipCursor(&c) && EqualRect(&b, &c)); GetCursorPos(&a); CHECK(PtInRect(&b, a)); }
    else if (!strcmp(way, "direct")) CHECK(IDirectInputDevice8_Acquire(d) == 0);
    else { ShowCursor(FALSE); if (strcmp(way, "middle")) listen(!strcmp(way, "only") ? RIDEV_NOLEGACY : 0); if (!strcmp(way, "raw")) CHECK(ClipCursor(&r)); if (!strcmp(way, "middle")) { a = middle(); CHECK(SetCursorPos(a.x, a.y)); POINT b; GetCursorPos(&b); CHECK(a.x == b.x && a.y == b.y); mid = 1; } }
    printf("go\n");
}
static void stop(void) {
    on = mid = 0; if (!strcmp(way, "direct")) CHECK(IDirectInputDevice8_Unacquire(d) == 0);
    else if (strcmp(way, "box")) { if (strcmp(way, "middle")) listen(RIDEV_REMOVE); ShowCursor(TRUE); }
    CHECK(ClipCursor(0)); RECT c; GetClipCursor(&c); CHECK(c.left <= 0 && c.right >= GetSystemMetrics(SM_CXSCREEN)); printf("free\n");
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_CHAR && w == 'g' && !on) begin(); if (m == WM_CHAR && w == 'f') stop();
    if (m == WM_CHAR && w == 'p') { POINT p = { 250, 120 }; ClientToScreen(h, &p); CHECK(SetCursorPos(p.x, p.y)); }
    if (m == WM_MOUSEMOVE) { if (on && !strcmp(way, "only")) legacy++; if (!on || !strcmp(way, "box")) printf("at %d %d\n", GET_X_LPARAM(l), GET_Y_LPARAM(l)); }
    if (m == WM_LBUTTONDOWN) { printf("button\n"); if (on && !strcmp(way, "only")) legacy++; }
    if (m == WM_INPUT) {
        RAWINPUT r; UINT n = 0; CHECK(w == RIM_INPUT && GetRawInputData((HRAWINPUT)l, RID_INPUT, 0, &n, sizeof(RAWINPUTHEADER)) == 0 && n == sizeof r); n = sizeof r; CHECK(GetRawInputData((HRAWINPUT)l, RID_INPUT, &r, &n, sizeof(RAWINPUTHEADER)) == sizeof r);
        CHECK(r.header.dwType == RIM_TYPEMOUSE && r.header.dwSize == sizeof r && r.data.mouse.usFlags == MOUSE_MOVE_RELATIVE); x += r.data.mouse.lLastX; y += r.data.mouse.lLastY; if (r.data.mouse.usButtonFlags & RI_MOUSE_LEFT_BUTTON_DOWN && !strcmp(way, "only")) printf("button (raw)\n");
    }
    if (m == WM_DESTROY) { over = 1; PostQuitMessage(0); } return DefWindowProcW(h, m, w, l);
}
int WINAPI WinMain(HINSTANCE i, HINSTANCE p, LPSTR line, int show) {
    setvbuf(stdout, 0, _IONBF, 0); lstrcpynA(way, line, 16); WNDCLASSW c = { 0, proc, 0, 0, i, 0, LoadCursorW(0, (LPCWSTR)IDC_ARROW), GetStockObject(WHITE_BRUSH), 0, L"look" }; RegisterClassW(&c);
    win = CreateWindowW(L"look", L"Looking around", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 600, 440, 0, 0, i, 0); MSG m;
    UINT n = 0; RAWINPUTDEVICELIST all[4]; CHECK(GetRawInputDeviceList(0, &n, sizeof all[0]) == 0 && n == 2 && GetRawInputDeviceList(all, &n, sizeof all[0]) == 2); RID_DEVICE_INFO f = { sizeof f }; UINT z = sizeof f; CHECK(GetRawInputDeviceInfoW(all[0].hDevice, RIDI_DEVICEINFO, &f, &z) == sizeof f && f.dwType == RIM_TYPEMOUSE && f.mouse.dwNumberOfButtons == 5);
    if (!strcmp(way, "direct")) { IDirectInput8W *q; CHECK(!DirectInput8Create(i, DIRECTINPUT_VERSION, &IID_IDirectInput8W, (void **)&q, 0) && !IDirectInput8_CreateDevice(q, &GUID_SysMouse, &d, 0) && !IDirectInputDevice8_SetDataFormat(d, &c_dfDIMouse) && !IDirectInputDevice8_SetCooperativeLevel(d, win, DISCL_FOREGROUND | DISCL_EXCLUSIVE)); }
    while (!over) {
        while (PeekMessageW(&m, 0, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageW(&m); }
        // (as a game does once for each of its pictures)
        if (on && mid) { POINT a, b = middle(); GetCursorPos(&a); if (a.x != b.x || a.y != b.y) { x += a.x - b.x; y += a.y - b.y; SetCursorPos(b.x, b.y); } }
        if (on && d) { DIMOUSESTATE s; if (!IDirectInputDevice8_GetDeviceState(d, sizeof s, &s)) { x += s.lX; y += s.lY; } }
        if (on && strcmp(way, "box") && (x != said[0] || y != said[1])) { printf("went %ld %ld\n", x, y); said[0] = x; said[1] = y; }
        Sleep(15);
    }
    if (legacy) printf("WRONG: %d messages it didn't want\n", legacy); printf("ALL RIGHT\n"); return 77;
}
