// Things dragged with the mouse: out of the three fields on the left (a file that's only made when it's let go, a text, and something only this program knows),
// and into the two on the right, which say what comes: the upper one takes everything itself, the lower one only files, as a message.
#define COBJMACROS
#include <windows.h>
#include <windowsx.h>
#include <ole2.h>
#include <shlobj.h>
#include <stdio.h>
static const WCHAR *words[] = { L"Drag this file", L"Drag this text", L"Drag this note" }; static WCHAR name[MAX_PATH] = L"C:\\dragged \u00e9.txt"; static UINT ours; static HWND top;
static const char *said(const WCHAR *t) { static char b[2][700]; static int n; char *p = b[n ^= 1]; WideCharToMultiByte(CP_UTF8, 0, t, -1, p, 700, 0, 0); return p; }
static HRESULT STDMETHODCALLTYPE same(IUnknown *t, REFIID i, void **o) { *o = t; return S_OK; }
static ULONG STDMETHODCALLTYPE one(IUnknown *t) { return 2; }
// (a 32 bit program's functions take off the stack what they were given: each needs as many as it has)
#define NONE(n, ...) static HRESULT STDMETHODCALLTYPE n(IDataObject *t, __VA_ARGS__) { return E_NOTIMPL; }
NONE(none1, void *a) NONE(none2, void *a, void *b) NONE(none3, void *a, void *b, BOOL c) NONE(none4, void *a, DWORD b, void *c, void *d) NONE(nokinds, DWORD a, void *b) NONE(noend, DWORD a)

// what's dragged
static int what, asked, looked, promised; static DWORD would;
static UINT kind(void) { return what == 0 ? CF_HDROP : what == 1 ? CF_UNICODETEXT : ours; }
static HRESULT STDMETHODCALLTYPE data(IDataObject *t, FORMATETC *f, STGMEDIUM *m) {
    if (f->cfFormat != kind() || !(f->tymed & TYMED_HGLOBAL) || f->lindex != -1) return DV_E_FORMATETC;
    HGLOBAL h = GlobalAlloc(GPTR, 900);
    if (what == 0) { DROPFILES *d = (void *)h; d->pFiles = sizeof *d; d->fWide = TRUE; wcscpy((WCHAR *)(d + 1), name); } else if (what == 1) wcscpy((WCHAR *)h, L"Dragged text, caf\u00e9\r\nand its second line"); else strcpy((char *)h, "ours alone");
    m->tymed = TYMED_HGLOBAL; m->hGlobal = h; m->pUnkForRelease = 0; asked++; return S_OK;
}
static HRESULT STDMETHODCALLTYPE canget(IDataObject *t, FORMATETC *f) { return f->cfFormat == kind() && f->tymed & TYMED_HGLOBAL ? S_OK : DV_E_FORMATETC; }
static IDataObjectVtbl datas = { (void *)same, (void *)one, (void *)one, data, (void *)none2, canget, (void *)none2, (void *)none3, (void *)nokinds, (void *)none4, (void *)noend, (void *)none1 }; static IDataObject thing = { &datas };
static HRESULT STDMETHODCALLTYPE goon(IDropSource *t, BOOL esc, DWORD keys) {
    if (esc) return DRAGDROP_S_CANCEL; if (keys & MK_LBUTTON) return S_OK; if (!would) return DRAGDROP_S_CANCEL;
    if (what == 0) { DWORD k; HANDLE f = CreateFileW(name, GENERIC_WRITE, 0, 0, CREATE_ALWAYS, 0, 0); WriteFile(f, "dragged", 7, &k, 0); CloseHandle(f); } promised = 1; return DRAGDROP_S_DROP;
}
static HRESULT STDMETHODCALLTYPE look(IDropSource *t, DWORD e) { would = e; looked++; return DRAGDROP_S_USEDEFAULTCURSORS; }
static IDropSourceVtbl froms = { (void *)same, (void *)one, (void *)one, goon, look }; static IDropSource from = { &froms };

// who takes it
static HWND taker, lower; static int overs, lit;
static int has(IDataObject *d, UINT k) { FORMATETC f = { k, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL }; return IDataObject_QueryGetData(d, &f) == S_OK; }
static DWORD wants(DWORD may) { return lit == 1 ? may & DROPEFFECT_COPY : lit == 2 ? may & DROPEFFECT_MOVE ? DROPEFFECT_MOVE : may & DROPEFFECT_COPY : lit == 3 ? may & DROPEFFECT_LINK : 0; }
static void show(int n) { lit = n; InvalidateRect(taker, 0, TRUE); }
static HRESULT STDMETHODCALLTYPE enter(IDropTarget *t, IDataObject *d, DWORD keys, POINTL p, DWORD *e) {
    overs = 0; show(has(d, CF_HDROP) ? 1 : has(d, CF_UNICODETEXT) ? 2 : has(d, ours) ? 3 : 0); printf("enter %s may %lu keys %lu\n", lit == 1 ? "files" : lit == 2 ? "text" : lit == 3 ? "ours" : "nothing", *e, keys);
    IEnumFORMATETC *all; FORMATETC f; if (IDataObject_EnumFormatEtc(d, DATADIR_GET, &all) == S_OK) { printf("kinds"); while (IEnumFORMATETC_Next(all, 1, &f, 0) == S_OK) printf(" %d", f.cfFormat); puts(""); IEnumFORMATETC_Release(all); }
    *e = wants(*e); return S_OK;
}
static HRESULT STDMETHODCALLTYPE over(IDropTarget *t, DWORD keys, POINTL p, DWORD *e) { POINT at; GetCursorPos(&at); if (++overs == 1) printf("over, %s\n", at.x == p.x && at.y == p.y ? "where the mouse is" : "WRONG place"); *e = wants(*e); return S_OK; }
static HRESULT STDMETHODCALLTYPE leave(IDropTarget *t) { puts("leave"); show(0); return S_OK; }
static void tell(const WCHAR *n) { char t[40] = ""; DWORD k = 0; HANDLE f = CreateFileW(n, GENERIC_READ, 1, 0, OPEN_EXISTING, 0, 0); ReadFile(f, t, 39, &k, 0); CloseHandle(f); while (k && t[k - 1] < 32) t[--k] = 0; printf("file %s with %s\n", said(n), t); }
static HRESULT STDMETHODCALLTYPE drop(IDropTarget *t, IDataObject *d, DWORD keys, POINTL p, DWORD *e) {
    FORMATETC f = { lit == 1 ? CF_HDROP : lit == 2 ? CF_UNICODETEXT : ours, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL }; STGMEDIUM m; POINT at = { p.x, p.y }; printf("drop, keys %lu%s\n", keys, WindowFromPoint(at) == taker ? "" : " WRONG place");
    if (IDataObject_GetData(d, &f, &m) != S_OK) puts("WRONG: it can't be had"); else {
        void *b = GlobalLock(m.hGlobal); if (lit == 1) { WCHAR n[MAX_PATH]; int k = DragQueryFileW(b, -1, 0, 0); for (int i = 0; i < k; i++) { DragQueryFileW(b, i, n, MAX_PATH); tell(n); } } else if (lit == 2) { char *c = (char *)said(b); for (char *x = c; *x; x++) if (*x == '\r') *x = '^'; else if (*x == '\n') *x = '$'; printf("text %s\n", c); } else printf("note %s\n", (char *)b);
        GlobalUnlock(m.hGlobal); ReleaseStgMedium(&m);
    }
    *e = wants(*e); show(0); return S_OK;
}
static IDropTargetVtbl tos = { (void *)same, (void *)one, (void *)one, enter, over, leave, drop }; static IDropTarget to = { &tos };

static void box(HDC d, RECT r, COLORREF c, const WCHAR *t) { HBRUSH b = CreateSolidBrush(c); FillRect(d, &r, b); DeleteObject(b); SetBkMode(d, TRANSPARENT); DrawTextW(d, t, -1, &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE); }
static LRESULT CALLBACK field(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_PAINT) { PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r; GetClientRect(h, &r); SelectObject(d, GetStockObject(DEFAULT_GUI_FONT)); box(d, r, h == taker && lit ? RGB(190, 230, 190) : RGB(225, 225, 225), h == lower ? L"Files go here" : lit == 1 ? L"These files?" : lit == 2 ? L"This text?" : lit == 3 ? L"This note?" : L"Anything goes here"); EndPaint(h, &p); return 0; }
    if (m == WM_DROPFILES) { WCHAR n[MAX_PATH]; POINT p; DragQueryPoint((HDROP)a, &p); DragQueryFileW((HDROP)a, 0, n, MAX_PATH); RECT r; GetClientRect(h, &r); printf("message with %d, %s\n", DragQueryFileW((HDROP)a, -1, 0, 0), PtInRect(&r, p) ? "in the field" : "WRONG place"); tell(n); DragFinish((HDROP)a); return 0; }
    return DefWindowProcW(h, m, a, b);
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_PAINT) { PAINTSTRUCT p; HDC d = BeginPaint(h, &p); SelectObject(d, GetStockObject(DEFAULT_GUI_FONT)); for (int i = 0; i < 3; i++) { RECT r = { 10, 10 + i * 80, 210, 80 + i * 80 }; box(d, r, RGB(205, 222, 245), words[i]); } EndPaint(h, &p); return 0; }
    if (m == WM_LBUTTONDOWN && GET_X_LPARAM(b) < 220) {
        DWORD e = 9; what = min(GET_Y_LPARAM(b) / 83, 2); asked = looked = promised = 0; would = 0; printf("pressed %d\n", what);
        HRESULT r = DoDragDrop(&thing, &from, what == 2 ? DROPEFFECT_LINK : DROPEFFECT_COPY | DROPEFFECT_MOVE, &e); printf("dragged %lx effect %lu, looked %d, asked %d, button %d\n", r, e, looked > 0, asked > 0, GetKeyState(VK_LBUTTON) < 0); return 0;
    }
    if (m == WM_CLOSE) { HRESULT one = RevokeDragDrop(taker), two = RevokeDragDrop(taker); printf("revoked %lx %lx\n", one, two); DestroyWindow(h); return 0; }
    if (m == WM_DESTROY) PostQuitMessage(0);
    return DefWindowProcW(h, m, a, b);
}
int main(int n, char **v) {
    setvbuf(stdout, 0, _IONBF, 0); OleInitialize(0); ours = RegisterClipboardFormatW(L"A note of this program's"); if (n > 1) MultiByteToWideChar(CP_UTF8, 0, v[1], -1, name, MAX_PATH);
    WNDCLASSW c = { 0, proc, 0, 0, GetModuleHandleW(0), 0, LoadCursor(0, IDC_ARROW), (HBRUSH)(COLOR_WINDOW + 1), 0, L"drag" }, k = c; RegisterClassW(&c); k.lpfnWndProc = field; k.lpszClassName = L"field"; RegisterClassW(&k);
    top = CreateWindowW(L"drag", L"Dragging", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 500, 300, 0, 0, 0, 0); taker = CreateWindowW(L"field", 0, WS_CHILD | WS_VISIBLE, 240, 10, 230, 130, top, (HMENU)5, 0, 0); lower = CreateWindowW(L"field", 0, WS_CHILD | WS_VISIBLE, 240, 150, 230, 80, top, (HMENU)6, 0, 0);
    DragAcceptFiles(lower, TRUE); HRESULT x = RegisterDragDrop(taker, &to), y = RegisterDragDrop(taker, &to); puts(x == S_OK && y == DRAGDROP_E_ALREADYREGISTERED ? "ready" : "WRONG: it isn't taken");
    MSG m; while (GetMessageW(&m, 0, 0, 0)) { TranslateMessage(&m); DispatchMessageW(&m); } OleUninitialize(); return 0;
}
