// Copies and pastes: c a text, f files, i a picture, p one with see-through dots as a .png; v says what there is to paste.
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <stdio.h>
#include <string.h>
static void give(UINT f, const void *p, size_t n) { HGLOBAL m = GlobalAlloc(GMEM_MOVEABLE, n); memcpy(GlobalLock(m), p, n); GlobalUnlock(m); printf("gave %u %d\n", f, SetClipboardData(f, m) != 0); }
static void copy(HWND h, char what) {
    if (!OpenClipboard(h)) { printf("WRONG: can't open\n"); return; } EmptyClipboard();
    if (what == 'c') { static const WCHAR t[] = L"From Windows: caf\u00e9\r\nsecond line"; give(CF_UNICODETEXT, t, sizeof t); }
    if (what == 'f') { char b[700] = {0}; DROPFILES *d = (void *)b; d->pFiles = sizeof *d; d->fWide = TRUE; WCHAR *p = (void *)(b + sizeof *d); p += GetEnvironmentVariableW(L"SKETCHES", p, 200); p += wsprintfW(p, L"\\River house.skt") + 1; p++; give(CF_HDROP, b, (char *)p - b); }
    if (what == 'i') { HDC s = GetDC(h), d = CreateCompatibleDC(s); HBITMAP b = CreateCompatibleBitmap(s, 60, 40); HGDIOBJ o = SelectObject(d, b); RECT r = {0, 0, 60, 40}, q = {0, 0, 30, 40}; HBRUSH c = CreateSolidBrush(RGB(200, 40, 0)), e = CreateSolidBrush(RGB(0, 90, 200)); FillRect(d, &r, c); FillRect(d, &q, e); SelectObject(d, o); printf("gave picture %d\n", SetClipboardData(CF_BITMAP, b) != 0); DeleteDC(d); DeleteObject(c); DeleteObject(e); ReleaseDC(h, s); }
    CloseClipboard();
}
static void paste(HWND h) {
    if (!OpenClipboard(h)) { printf("WRONG: can't open\n"); return; } UINT png = RegisterClipboardFormatA("PNG");
    HGLOBAL m = GetClipboardData(CF_UNICODETEXT); if (m) { char b[600]; WideCharToMultiByte(CP_UTF8, 0, GlobalLock(m), -1, b, 600, 0, 0); for (char *c = b; *c; c++) if (*c == '\r') *c = '^'; else if (*c == '\n') *c = '$'; printf("text %s\n", b); GlobalUnlock(m); }
    HDROP d = GetClipboardData(CF_HDROP); if (d) { int n = DragQueryFileA(d, -1, 0, 0); char b[300]; DragQueryFileA(d, 0, b, 300); printf("files %d %s %s\n", n, b, GetFileAttributesA(b) == INVALID_FILE_ATTRIBUTES ? "not there" : "there"); }
    HBITMAP b = GetClipboardData(CF_BITMAP); if (b) { BITMAP i; GetObjectA(b, sizeof i, &i); HDC s = GetDC(h), c = CreateCompatibleDC(s); HGDIOBJ o = SelectObject(c, b); COLORREF l = GetPixel(c, 2, 2), r = GetPixel(c, i.bmWidth - 3, 2); SelectObject(c, o); DeleteDC(c); printf("picture %ld %ld %06lx %06lx png %d\n", i.bmWidth, i.bmHeight, l, r, IsClipboardFormatAvailable(png)); BitBlt(s, 0, 0, 0, 0, 0, 0, 0, SRCCOPY); ReleaseDC(h, s); }
    if (!m && !d && !b) printf("nothing\n"); CloseClipboard();
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_CHAR && strchr("cfi", (int)w)) copy(h, (char)w); if (m == WM_CHAR && w == 'v') paste(h); if (m == WM_CLIPBOARDUPDATE) printf("new\n"); if (m == WM_DESTROY) PostQuitMessage(7);
    return DefWindowProcA(h, m, w, l);
}
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); WNDCLASSA c = {0}; c.lpfnWndProc = proc; c.hInstance = GetModuleHandleA(0); c.lpszClassName = "paste"; c.hCursor = LoadCursorA(0, IDC_ARROW); c.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1); RegisterClassA(&c);
    HWND h = CreateWindowA("paste", "Copy and paste", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 420, 260, 0, 0, c.hInstance, 0); printf("listens %d\n", AddClipboardFormatListener(h)); MSG m; while (GetMessageA(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageA(&m); } return m.wParam;
}
