// The made-up program of the approved picture, as its makers would have written it for Windows: a menu, a row of standard parts, a drawing and a bar
// at the bottom. It says on its output what it's told, for the test that uses it.
#include <windows.h>
#include <stdlib.h>
#include <commctrl.h>
#include <commdlg.h>
#include <shellapi.h>
#include <stdio.h>
#include "sketcher.h"
static HINSTANCE inst; static HWND width, snap, bar, label; static HMENU menu; static int grid = 1;
static int sc(HWND h, int v) { HDC d = GetDC(h); int n = MulDiv(v, GetDeviceCaps(d, LOGPIXELSY), 96); ReleaseDC(h, d); return n; }
#define TOOLS 44

static void draw(HWND h, HDC d, RECT r) {
    int top = sc(h, TOOLS); RECT t = {0, 0, r.right, top}; FillRect(d, &t, GetSysColorBrush(COLOR_SCROLLBAR)); SetRect(&t, 0, top, r.right, r.bottom);
    HBRUSH paper = CreateSolidBrush(RGB(0xf4, 0xf2, 0xec)); FillRect(d, &t, paper); DeleteObject(paper);
    if (grid) { HPEN g = CreatePen(PS_SOLID, 1, RGB(0xe6, 0xe5, 0xdf)); SelectObject(d, g); int k = sc(h, 27); for (int x = k; x < r.right; x += k) { MoveToEx(d, x, top, 0); LineTo(d, x, r.bottom); } for (int y = top + k; y < r.bottom; y += k) { MoveToEx(d, 0, y, 0); LineTo(d, r.right, y); } SelectObject(d, GetStockObject(BLACK_PEN)); DeleteObject(g); }
    HPEN p = CreatePen(PS_SOLID, sc(h, 3), RGB(0x24, 0x36, 0x4b)); SelectObject(d, p); SelectObject(d, GetStockObject(NULL_BRUSH));
#define X(v) sc(h, v)
#define Y(v) (top + sc(h, v))
    Rectangle(d, X(318), Y(248), X(690), Y(394)); POINT roof[3] = {{X(290), Y(264)}, {X(502), Y(142)}, {X(718), Y(264)}}; Polyline(d, roof, 3); POINT in[3] = {{X(318), Y(248)}, {X(502), Y(152)}, {X(690), Y(248)}}; Polyline(d, in, 3);
    Rectangle(d, X(385), Y(307), X(454), Y(394)); Rectangle(d, X(540), Y(297), X(628), Y(351)); MoveToEx(d, X(584), Y(297), 0); LineTo(d, X(584), Y(351)); SelectObject(d, GetStockObject(BLACK_PEN)); DeleteObject(p);
    p = CreatePen(PS_SOLID, sc(h, 2), RGB(0x2e, 0x8f, 0xdb)); SelectObject(d, p); POINT w[4] = {{X(58), Y(446)}, {X(330), Y(380)}, {X(560), Y(510)}, {X(1010), Y(462)}}; PolyBezier(d, w, 4); for (int i = 0; i < 4; i++) w[i].y += sc(h, 34); PolyBezier(d, w, 4); SelectObject(d, GetStockObject(BLACK_PEN)); DeleteObject(p);
}
static INT_PTR CALLBACK settings(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_INITDIALOG) {
        printf("dialog %d\n", (int)b); const char *c[4] = {"River blue", "Roof green", "Brick red", "Night black"}; for (int i = 0; i < 4; i++) SendDlgItemMessageA(h, ID_COLOR, CB_ADDSTRING, 0, (LPARAM)c[i]); SendDlgItemMessageA(h, ID_COLOR, CB_SETCURSEL, 0, 0);
        for (int i = 1; i < 9; i++) { char t[30]; sprintf(t, "Layer %d", i); SendDlgItemMessageA(h, ID_LIST, LB_ADDSTRING, 0, (LPARAM)t); } SendDlgItemMessageA(h, ID_LIST, LB_SETCURSEL, 1, 0);
        CheckRadioButton(h, ID_ONE, ID_THREE, ID_ONE); CheckDlgButton(h, ID_GREEN, BST_CHECKED); SetDlgItemTextA(h, ID_NAME, "River house"); SetDlgItemTextA(h, ID_NOTES, "Two windows\r\nA red door"); return TRUE;
    }
    if (m == WM_COMMAND && LOWORD(a) == IDOK) {
        char n[90], t[200], c[40]; GetDlgItemTextA(h, ID_NAME, n, 90); GetDlgItemTextA(h, ID_NOTES, t, 200); GetDlgItemTextA(h, ID_COLOR, c, 40); for (char *q = t; *q; q++) if (*q == '\r' || *q == '\n') *q = '/';
        char s[40]; GetDlgItemTextA(h, ID_SECRET, s, 40); int corner = 0; for (int i = 0; i < 3; i++) if (IsDlgButtonChecked(h, ID_ONE + i)) corner = i + 1;
        printf("settings name=%s notes=%s color=%s layer=%d corner=%d green=%d secret=%s\n", n, t, c, (int)SendDlgItemMessageA(h, ID_LIST, LB_GETCURSEL, 0, 0), corner, (int)IsDlgButtonChecked(h, ID_GREEN), s); EndDialog(h, 1); return TRUE;
    }
    if (m == WM_COMMAND && LOWORD(a) == IDCANCEL) { EndDialog(h, 2); return TRUE; }
    return FALSE;
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_CREATE: {
        HFONT f = (HFONT)GetStockObject(DEFAULT_GUI_FONT);
        label = CreateWindowA("STATIC", "Line width", WS_CHILD | WS_VISIBLE | SS_CENTERIMAGE, sc(h, 16), sc(h, 8), sc(h, 70), sc(h, 28), h, 0, inst, 0);
        width = CreateWindowA("COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST, sc(h, 266), sc(h, 9), sc(h, 66), sc(h, 200), h, (HMENU)301, inst, 0); for (int i = 1; i < 7; i++) { char t[4]; sprintf(t, "%d", i); SendMessageA(width, CB_ADDSTRING, 0, (LPARAM)t); } SendMessageA(width, CB_SETCURSEL, 2, 0);
        snap = CreateWindowA("BUTTON", "Snap to grid", WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX, sc(h, 352), sc(h, 10), sc(h, 110), sc(h, 24), h, (HMENU)302, inst, 0); SendMessageA(snap, BM_SETCHECK, BST_CHECKED, 0);
        bar = CreateWindowA(STATUSCLASSNAMEA, "Ready", WS_CHILD | WS_VISIBLE | SBARS_SIZEGRIP, 0, 0, 0, 0, h, (HMENU)303, inst, 0);
        SendMessageA(label, WM_SETFONT, (WPARAM)f, 0); SendMessageA(width, WM_SETFONT, (WPARAM)f, 0); SendMessageA(snap, WM_SETFONT, (WPARAM)f, 0); DragAcceptFiles(h, TRUE); return 0; }
    case WM_SIZE: { SendMessageA(bar, WM_SIZE, 0, 0); int e[2] = {LOWORD(b) - sc(h, 220), -1}; SendMessageA(bar, SB_SETPARTS, 2, (LPARAM)e); SendMessageA(bar, SB_SETTEXTA, 0, (LPARAM)"Ready"); SendMessageA(bar, SB_SETTEXTA, 1, (LPARAM)"\t\t1100 \xc3\x97 560 \xc2\xb7 100%"); printf("size %d %d\n", LOWORD(b), HIWORD(b)); InvalidateRect(h, 0, TRUE); return 0; }
    case WM_ERASEBKGND: return 1;
    case WM_PAINT: { PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r; GetClientRect(h, &r); draw(h, d, r); EndPaint(h, &p); return 0; }
    case WM_CTLCOLORSTATIC: case WM_CTLCOLORBTN: SetBkMode((HDC)a, TRANSPARENT); SetTextColor((HDC)a, GetSysColor(COLOR_MENUTEXT)); return (LRESULT)GetSysColorBrush(COLOR_SCROLLBAR);
    case WM_LBUTTONDOWN: printf("press %d %d\n", (short)LOWORD(b), (short)HIWORD(b)); SetCapture(h); return 0;
    case WM_LBUTTONUP: printf("let go %d %d\n", (short)LOWORD(b), (short)HIWORD(b)); ReleaseCapture(); return 0;
    case WM_LBUTTONDBLCLK: printf("twice\n"); return 0;
    case WM_MOUSEWHEEL: printf("wheel %d\n", GET_WHEEL_DELTA_WPARAM(a)); return 0;
    case WM_CHAR: printf("char %d\n", (int)a); return 0;
    case WM_CONTEXTMENU: { HMENU c = CreatePopupMenu(); AppendMenuA(c, MF_STRING, 401, "&Copy this\tCtrl+C"); AppendMenuA(c, MF_STRING | MF_GRAYED, 402, "Paste"); AppendMenuA(c, MF_SEPARATOR, 0, 0); AppendMenuA(c, MF_STRING | MF_CHECKED, 403, "Show it"); int got = TrackPopupMenu(c, TPM_RETURNCMD | TPM_RIGHTBUTTON, (short)LOWORD(b), (short)HIWORD(b), 0, h, 0); printf("picked %d\n", got); DestroyMenu(c); return 0; }
    case WM_DROPFILES: { char n[300]; UINT k = DragQueryFileA((HDROP)a, 0xffffffff, 0, 0); DragQueryFileA((HDROP)a, 0, n, 300); printf("dropped %u %s\n", k, n); DragFinish((HDROP)a); return 0; }
    case WM_DPICHANGED: printf("dpi %d\n", LOWORD(a)); return 0;
    case WM_COMMAND:
        printf("command %d %d\n", LOWORD(a), HIWORD(a));
        switch (LOWORD(a)) {
        case ID_EXIT: DestroyWindow(h); break;
        case ID_GRID: grid = !grid; CheckMenuItem(menu, ID_GRID, grid ? MF_CHECKED : MF_UNCHECKED); InvalidateRect(h, 0, TRUE); break;
        case ID_SETTINGS: printf("ended %d\n", (int)DialogBoxParamA(inst, MAKEINTRESOURCEA(2), h, settings, 42)); break;
        case ID_ABOUT: { char t[80]; LoadStringA(inst, 300, t, 80); printf("answer %d\n", MessageBoxA(h, t, "About Sketcher", MB_ICONINFORMATION | MB_OKCANCEL)); break; }
        case ID_NEW: printf("answer %d\n", MessageBoxA(h, "River house.skt was changed. Do you want to save what you changed before you begin a new drawing?", "Sketcher", MB_ICONQUESTION | MB_YESNOCANCEL)); break;
        case ID_OPEN: { char n[300] = ""; OPENFILENAMEA o = {sizeof o}; o.hwndOwner = h; o.lpstrFilter = "Sketch (*.skt)\0*.skt\0Everything\0*.*\0"; o.lpstrFile = n; o.nMaxFile = 300; o.lpstrInitialDir = getenv("SKETCHES"); o.Flags = OFN_FILEMUSTEXIST; int ok = GetOpenFileNameA(&o); printf("open %d %s\n", ok, ok ? n + o.nFileOffset : ""); break; }
        case ID_SAVEAS: { char n[300] = "River house 2.skt"; OPENFILENAMEA o = {sizeof o}; o.hwndOwner = h; o.lpstrFilter = "Sketch (*.skt)\0*.skt\0Everything\0*.*\0"; o.lpstrFile = n; o.nMaxFile = 300; o.lpstrDefExt = "skt"; o.Flags = OFN_OVERWRITEPROMPT; int ok = GetSaveFileNameA(&o); printf("save %d %s\n", ok, ok ? n + o.nFileOffset : ""); break; }
        } return 0;
    case WM_CLOSE: printf("close\n"); DestroyWindow(h); return 0;
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcA(h, m, a, b);
}
int WINAPI WinMain(HINSTANCE i, HINSTANCE p, LPSTR line, int show) {
    setvbuf(stdout, 0, _IONBF, 0); inst = i; INITCOMMONCONTROLSEX ic = {sizeof ic, ICC_BAR_CLASSES}; InitCommonControlsEx(&ic);
    WNDCLASSA c = {0}; c.style = CS_DBLCLKS; c.lpfnWndProc = proc; c.hInstance = i; c.lpszClassName = "sketcher"; c.hCursor = LoadCursorA(0, IDC_CROSS); c.hIcon = LoadIconA(i, MAKEINTRESOURCEA(1)); RegisterClassA(&c);
    menu = LoadMenuA(i, MAKEINTRESOURCEA(1)); HACCEL keys = LoadAcceleratorsA(i, MAKEINTRESOURCEA(1));
    HDC s = GetDC(0); int dpi = GetDeviceCaps(s, LOGPIXELSY); ReleaseDC(0, s); RECT r = {0, 0, MulDiv(1060, dpi, 96), MulDiv(630, dpi, 96)}; AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, TRUE);
    HWND h = CreateWindowA("sketcher", "River house.skt - Sketcher", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, 0, r.right - r.left, r.bottom - r.top, 0, menu, i, 0); ShowWindow(h, show ? show : SW_SHOW); printf("open\n");
    MSG m; while (GetMessageA(&m, 0, 0, 0) > 0) if (!TranslateAcceleratorA(h, keys, &m)) { TranslateMessage(&m); DispatchMessageA(&m); } printf("the end\n"); return 7;
}
