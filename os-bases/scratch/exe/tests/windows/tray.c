// A program that lives beside the clock: its icon, its menu, what it says there, and its window when the icon is clicked.
#include <windows.h>
#include <shellapi.h>
#include <stdio.h>
#include <string.h>
static NOTIFYICONDATAA d; static int loud = 1, away; static HWND win;
static HICON picture(COLORREF c) {
    HDC s = GetDC(0), m = CreateCompatibleDC(s); HBITMAP b = CreateCompatibleBitmap(s, 32, 32), k = CreateBitmap(32, 32, 1, 1, 0); HGDIOBJ o = SelectObject(m, k); RECT r = {0, 0, 32, 32}; FillRect(m, &r, GetStockObject(WHITE_BRUSH)); SelectObject(m, GetStockObject(BLACK_BRUSH)); SelectObject(m, GetStockObject(BLACK_PEN));
    POINT p[] = {{16, 2}, {30, 30}, {2, 30}}; Polygon(m, p, 3); SelectObject(m, b); FillRect(m, &r, GetStockObject(BLACK_BRUSH)); HBRUSH h = CreateSolidBrush(c); SelectObject(m, h); Polygon(m, p, 3); SelectObject(m, o); DeleteDC(m); DeleteObject(h); ReleaseDC(0, s);
    ICONINFO i = {TRUE, 0, 0, k, b}; HICON r2 = CreateIconIndirect(&i); DeleteObject(b); DeleteObject(k); return r2;
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_APP + 1:
        printf("icon %u %lx\n", (unsigned)w, (long)l);
        if (l == WM_LBUTTONUP) { ShowWindow(h, SW_SHOW); SetForegroundWindow(h); }
        if (l == WM_RBUTTONUP) {
            HMENU f = CreatePopupMenu(), g = CreatePopupMenu(); AppendMenuA(g, MF_STRING | (away ? 0 : MF_CHECKED), 21, "&Near"); AppendMenuA(g, MF_STRING | (away ? MF_CHECKED : 0), 22, "&Far away");
            AppendMenuA(f, MF_STRING, 11, "&Open the watcher"); AppendMenuA(f, MF_STRING | (loud ? MF_CHECKED : 0), 12, "Ring && blink"); AppendMenuA(f, MF_POPUP, (UINT_PTR)g, "&Where"); AppendMenuA(f, MF_STRING | MF_GRAYED, 13, "Not today"); AppendMenuA(f, MF_SEPARATOR, 0, 0); AppendMenuA(f, MF_STRING, 19, "E&xit");
            POINT p; GetCursorPos(&p); SetForegroundWindow(h); int got = TrackPopupMenu(f, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, 0); printf("picked %d\n", got); DestroyMenu(f);
            if (got == 12) { loud = !loud; d.uFlags = NIF_INFO; strcpy(d.szInfoTitle, "Somebody's at the door"); strcpy(d.szInfo, "It rang < 1 minute ago."); printf("note %d\n", Shell_NotifyIconA(NIM_MODIFY, &d)); }
            if (got == 11) ShowWindow(h, SW_SHOW);
            if (got == 22) { away = 1; d.uFlags = NIF_ICON | NIF_TIP; strcpy(d.szTip, "Far away"); d.hIcon = picture(RGB(0, 200, 0)); printf("changed %d\n", Shell_NotifyIconA(NIM_MODIFY, &d)); }
            if (got == 19) DestroyWindow(h);
        }
        return 0;
    case WM_CLOSE: ShowWindow(h, SW_HIDE); printf("hidden\n"); return 0;
    case WM_DESTROY: d.uFlags = 0; printf("gone %d\n", Shell_NotifyIconA(NIM_DELETE, &d)); PostQuitMessage(7); return 0;
    }
    return DefWindowProcA(h, m, w, l);
}
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); WNDCLASSA c = {0}; c.lpfnWndProc = proc; c.hInstance = GetModuleHandleA(0); c.lpszClassName = "watcher"; c.hCursor = LoadCursorA(0, IDC_ARROW); c.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1); c.hIcon = picture(RGB(240, 60, 60)); RegisterClassA(&c);
    win = CreateWindowExA(0, "watcher", "Door watcher", WS_OVERLAPPEDWINDOW, 300, 200, 420, 240, 0, 0, c.hInstance, 0); CreateWindowA("STATIC", "Nobody's at the door.", WS_CHILD | WS_VISIBLE, 24, 24, 300, 24, win, 0, 0, 0);
    d.cbSize = sizeof d; d.hWnd = win; d.uID = 5; d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP; d.uCallbackMessage = WM_APP + 1; d.hIcon = c.hIcon; strcpy(d.szTip, "Door watcher");
    printf("there %d\n", Shell_NotifyIconA(NIM_ADD, &d)); printf("twice %d\n", Shell_NotifyIconA(NIM_ADD, &d));
    MSG m; while (GetMessageA(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageA(&m); } return m.wParam;
}
