// A window that opens, paints, is asked things and closes, all checked by itself: what comes, in which order, and what's in its picture.
#include <windows.h>
#include <stdio.h>
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
static char order[400]; static int painted = 0, ticks = 0, posted = 0, sized = 0; static DWORD mainthread;
static void note(const char *s) { if (strlen(order) < 380) { strcat(order, s); strcat(order, " "); } }

static LRESULT CALLBACK child(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_PAINT) { PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r; GetClientRect(h, &r); HBRUSH g = CreateSolidBrush(RGB(0, 200, 0)); FillRect(d, &r, g); DeleteObject(g); EndPaint(h, &p); return 0; }
    return DefWindowProcA(h, m, a, b);
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_NCCREATE: note("nccreate"); CHECK(!strcmp(((CREATESTRUCTA *)b)->lpszName, "First window") && ((CREATESTRUCTA *)b)->lpCreateParams == (void *)77); break;
    case WM_CREATE: note("create"); break;
    case WM_SIZE: sized++; if (sized == 1) note("size"); break;
    case WM_SHOWWINDOW: note(a ? "show" : "hide"); break;
    case WM_ACTIVATE: note(LOWORD(a) ? "active" : "inactive"); break;
    case WM_SETFOCUS: note("focus"); break;
    case WM_PAINT: {
        PAINTSTRUCT p; HDC d = BeginPaint(h, &p); if (!painted++) note("paint");
        RECT r; GetClientRect(h, &r);
        SetTextColor(d, RGB(20, 20, 20)); SetBkMode(d, TRANSPARENT); DrawTextA(d, "Painted by a Windows program", -1, &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        EndPaint(h, &p); return 0; }
    case WM_TIMER: if (++ticks == 3) { KillTimer(h, 5); PostMessageA(h, WM_APP, 1, 2); } return 0;
    case WM_APP: posted = (int)(a + b); CHECK(!InSendMessage()); DestroyWindow(h); return 0;
    case WM_APP + 1: CHECK(GetCurrentThreadId() == mainthread && InSendMessage()); return (LRESULT)a * 2;
    case WM_DESTROY: note("destroy"); PostQuitMessage(5); return 0;
    case WM_NCDESTROY: note("ncdestroy"); break;
    }
    return DefWindowProcA(h, m, a, b);
}
static DWORD WINAPI other(LPVOID h) { return (DWORD)SendMessageA((HWND)h, WM_APP + 1, 21, 0); }

int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); mainthread = GetCurrentThreadId();
    WNDCLASSA c = {0}; c.lpfnWndProc = proc; c.hInstance = GetModuleHandleA(0); c.lpszClassName = "first"; c.hbrBackground = (HBRUSH)GetStockObject(WHITE_BRUSH); c.hCursor = LoadCursorA(0, IDC_ARROW); c.hIcon = LoadIconA(0, IDI_APPLICATION); c.cbWndExtra = 16;
    CHECK(RegisterClassA(&c)); CHECK(!RegisterClassA(&c) && GetLastError() == ERROR_CLASS_ALREADY_EXISTS);
    WNDCLASSA k = c; k.lpfnWndProc = child; k.lpszClassName = "inner"; k.hbrBackground = 0; CHECK(RegisterClassA(&k));
    RECT w = {0, 0, 480, 300}; CHECK(AdjustWindowRect(&w, WS_OVERLAPPEDWINDOW, FALSE));
    HWND h = CreateWindowExA(0, "first", "First window", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 100, 80, w.right - w.left, w.bottom - w.top, 0, 0, c.hInstance, (void *)77); CHECK(h && IsWindow(h) && !IsWindowVisible(h));
    RECT r; GetClientRect(h, &r); CHECK(r.right == 480 && r.bottom == 300);
    HWND i = CreateWindowExA(0, "inner", "", WS_CHILD | WS_VISIBLE, 20, 30, 60, 40, h, (HMENU)9, c.hInstance, 0); CHECK(i && GetParent(i) == h && GetDlgItem(h, 9) == i && IsChild(h, i));
    CHECK(SetWindowLongPtrA(h, GWLP_USERDATA, 1234) == 0 && GetWindowLongPtrA(h, GWLP_USERDATA) == 1234); SetWindowLongPtrA(h, 8, -5); CHECK(GetWindowLongPtrA(h, 8) == -5 && GetWindowLongPtrA(h, 0) == 0);
    char t[40]; CHECK(GetWindowTextA(h, t, 40) == 12 && !strcmp(t, "First window")); WCHAR u[40]; CHECK(GetWindowTextW(h, u, 40) == 12 && u[0] == 'F'); SetWindowTextW(h, L"H\xe9!"); CHECK(GetWindowTextA(h, t, 40) == 4 && !strcmp(t, "H\xc3\xa9!")); CHECK(GetWindowTextLengthA(h) == 4 && GetWindowTextLengthW(h) == 3); SetWindowTextA(h, "First window");
    CHECK(GetClassNameA(h, t, 40) == 5 && !strcmp(t, "first")); CHECK(FindWindowA("first", 0) == h);
    ShowWindow(h, SW_SHOW); CHECK(IsWindowVisible(h)); UpdateWindow(h); CHECK(painted == 1); CHECK(GetFocus() == h && GetActiveWindow() == h);
    HDC d = GetDC(h); CHECK(GetPixel(d, 5, 5) == RGB(255, 255, 255)); ReleaseDC(h, d);
    d = GetDC(i); CHECK(GetPixel(d, 3, 3) == RGB(0, 200, 0)); ReleaseDC(i, d); d = GetDC(h); CHECK(GetPixel(d, 25, 35) == CLR_INVALID || GetPixel(d, 25, 35) == RGB(0, 200, 0)); ReleaseDC(h, d);
    POINT p = {0, 0}; ClientToScreen(i, &p); ScreenToClient(h, &p); CHECK(p.x == 20 && p.y == 30);
    RECT in = {10, 10, 30, 30}; InvalidateRect(h, &in, TRUE); CHECK(GetUpdateRect(h, &r, FALSE) && r.left == 10 && r.bottom == 30); ValidateRect(h, 0); CHECK(!GetUpdateRect(h, 0, FALSE)); InvalidateRect(h, &in, TRUE);
    HANDLE th = CreateThread(0, 0, other, h, 0, 0); MSG m; DWORD n = 0;
    while (MsgWaitForMultipleObjects(1, &th, FALSE, 5000, QS_ALLINPUT) != WAIT_OBJECT_0) while (PeekMessageA(&m, 0, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageA(&m); }
    GetExitCodeThread(th, &n); CHECK(n == 42);
    PostMessageA(h, WM_APP + 9, 1, 0); CHECK(PeekMessageA(&m, h, WM_APP + 9, WM_APP + 9, PM_NOREMOVE) && m.wParam == 1); CHECK(PeekMessageA(&m, h, WM_APP + 9, WM_APP + 9, PM_REMOVE)); CHECK(!PeekMessageA(&m, h, WM_APP + 9, WM_APP + 9, PM_REMOVE));
    CHECK(SetTimer(h, 5, 400, 0)); int got; while ((got = GetMessageA(&m, 0, 0, 0)) > 0) { TranslateMessage(&m); DispatchMessageA(&m); }
    CHECK(got == 0 && m.wParam == 5 && ticks == 3 && posted == 3 && !IsWindow(h) && !IsWindow(i));
    printf("%s\n", order); CHECK(!strncmp(order, "nccreate create show active focus size paint", 44) && strstr(order, "destroy ncdestroy"));
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 0;
}
