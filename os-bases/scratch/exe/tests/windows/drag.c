// Files dragged with the mouse, out of this window and into it. The left half is where they come from, the right half takes them. It answers for itself.
#define COBJMACROS
#include <windows.h>
#include <ole2.h>
#include <shlobj.h>
#include <stdio.h>
static const WCHAR *name = L"C:\\dragged \u00e9.txt"; static WCHAR got[MAX_PATH]; static int entered, dropped, asked, looked, promised;

// what's dragged: one file, which is only made when it's let go
static HRESULT STDMETHODCALLTYPE same(IUnknown *t, REFIID i, void **o) { *o = t; return S_OK; }
static ULONG STDMETHODCALLTYPE one(IUnknown *t) { return 2; }
static HRESULT STDMETHODCALLTYPE data(IDataObject *t, FORMATETC *f, STGMEDIUM *m) {
    if (f->cfFormat != CF_HDROP || !(f->tymed & TYMED_HGLOBAL) || f->lindex != -1) return DV_E_FORMATETC;
    if (!promised) puts("WRONG: asked for before it was let go");
    HGLOBAL h = GlobalAlloc(GPTR, sizeof(DROPFILES) + 200); DROPFILES *d = (void *)h; d->pFiles = sizeof *d; d->fWide = TRUE; wcscpy((WCHAR *)(d + 1), name);
    m->tymed = TYMED_HGLOBAL; m->hGlobal = h; m->pUnkForRelease = 0; asked++; return S_OK;
}
static HRESULT STDMETHODCALLTYPE canget(IDataObject *t, FORMATETC *f) { return f->cfFormat == CF_HDROP && f->tymed & TYMED_HGLOBAL ? S_OK : DV_E_FORMATETC; }
static HRESULT STDMETHODCALLTYPE none(void) { return E_NOTIMPL; }
static IDataObjectVtbl datas = { (void *)same, (void *)one, (void *)one, data, 0, canget }; static IDataObject thing = { &datas };
static DWORD would;
static HRESULT STDMETHODCALLTYPE goon(IDropSource *t, BOOL esc, DWORD keys) { if (esc) return DRAGDROP_S_CANCEL; if (keys & MK_LBUTTON) return S_OK; if (!would) return DRAGDROP_S_CANCEL; DWORD k; HANDLE f = CreateFileW(name, GENERIC_WRITE, 0, 0, CREATE_ALWAYS, 0, 0); WriteFile(f, "dragged", 7, &k, 0); CloseHandle(f); promised = 1; return DRAGDROP_S_DROP; }
static HRESULT STDMETHODCALLTYPE look(IDropSource *t, DWORD e) { would = e; looked++; return DRAGDROP_S_USEDEFAULTCURSORS; }
static IDropSourceVtbl froms = { (void *)same, (void *)one, (void *)one, goon, look }; static IDropSource from = { &froms };

static HRESULT STDMETHODCALLTYPE enter(IDropTarget *t, IDataObject *d, DWORD keys, POINTL p, DWORD *e) {
    FORMATETC f = { CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL }, g; IEnumFORMATETC *all; ULONG n = 0;
    if (IDataObject_QueryGetData(d, &f) != S_OK || IDataObject_EnumFormatEtc(d, DATADIR_GET, &all) != S_OK || IEnumFORMATETC_Next(all, 1, &g, &n) != S_OK || n != 1 || g.cfFormat != CF_HDROP || g.tymed != TYMED_HGLOBAL || IEnumFORMATETC_Next(all, 1, &g, &n) != S_FALSE) puts("WRONG: what it is can't be seen"); else IEnumFORMATETC_Release(all);
    entered++; *e = DROPEFFECT_COPY; return S_OK;
}
static HRESULT STDMETHODCALLTYPE over(IDropTarget *t, DWORD keys, POINTL p, DWORD *e) { *e = DROPEFFECT_COPY; return S_OK; }
static HRESULT STDMETHODCALLTYPE leave(IDropTarget *t) { puts("WRONG: it left"); return S_OK; }
static HRESULT STDMETHODCALLTYPE drop(IDropTarget *t, IDataObject *d, DWORD keys, POINTL p, DWORD *e) {
    FORMATETC f = { CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL }; STGMEDIUM m; POINT at = { p.x, p.y }; RECT r; HWND h = WindowFromPoint(at);
    GetWindowRect(h, &r); if (!PtInRect(&r, at) || GetDlgCtrlID(h) != 5) printf("WRONG: it fell at %ld %ld\n", p.x, p.y);
    if (IDataObject_GetData(d, &f, &m) == S_OK) { DragQueryFileW((HDROP)m.hGlobal, 0, got, MAX_PATH); ReleaseStgMedium(&m); } dropped++; *e = DROPEFFECT_COPY; return S_OK;
}
static IDropTargetVtbl tos = { (void *)same, (void *)one, (void *)one, enter, over, leave, drop }; static IDropTarget to = { &tos };

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_LBUTTONDOWN) { DWORD e = 9; puts("pressed"); fflush(stdout); HRESULT r = DoDragDrop(&thing, &from, DROPEFFECT_COPY | DROPEFFECT_MOVE, &e); printf("dragged %lx effect %lu, looked %d, asked %d\n", r, e, looked > 0, asked); fflush(stdout); return 0; }
    if (m == WM_TIMER && dropped) { KillTimer(h, 1); WCHAR b[MAX_PATH]; char t[20] = ""; DWORD k; HANDLE f = CreateFileW(got, GENERIC_READ, 1, 0, OPEN_EXISTING, 0, 0); ReadFile(f, t, 19, &k, 0); CloseHandle(f); puts(entered == 1 && !strcmp(t, "dragged") && !(GetKeyState(VK_LBUTTON) & 0x8000) ? "ALL RIGHT" : "WRONG: it isn't what was dragged"); fflush(stdout); }
    if (m == WM_CLOSE) { RevokeDragDrop(GetDlgItem(h, 5)); DestroyWindow(h); return 0; }
    if (m == WM_DESTROY) PostQuitMessage(0);
    return DefWindowProcW(h, m, a, b);
}
int main(void) {
    datas.GetDataHere = (void *)none; OleInitialize(0); WNDCLASSW c = { 0, proc, 0, 0, GetModuleHandleW(0), 0, LoadCursor(0, IDC_ARROW), (HBRUSH)(COLOR_WINDOW + 1), 0, L"drag" }; RegisterClassW(&c);
    HWND h = CreateWindowW(L"drag", L"Dragging", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 500, 300, 0, 0, 0, 0), t = CreateWindowExW(WS_EX_CLIENTEDGE, L"LISTBOX", 0, WS_CHILD | WS_VISIBLE, 250, 10, 220, 230, h, (HMENU)5, 0, 0);
    if (RegisterDragDrop(t, &to) != S_OK || RegisterDragDrop(t, &to) != DRAGDROP_E_ALREADYREGISTERED) puts("WRONG: it isn't taken"); SetTimer(h, 1, 100, 0); puts("ready"); fflush(stdout);
    MSG m; while (GetMessageW(&m, 0, 0, 0)) { TranslateMessage(&m); DispatchMessageW(&m); } OleUninitialize(); return 0;
}
