// Structs that travel: in messages both ways, through procedures put on top of others, and to hooks. What goes in has to come out the same, in 64 and in 32 bit.
#include <windows.h>
#include <commctrl.h>
#include <stdio.h>
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
static HWND top, tree, tip, list, combo, edit, own; static WNDPROC was, of_list; static int measured, drawn, deleted, asked, told, moved, hooked, got, copied, filtered; static HTREEITEM picked; static char pickedtext[40];
struct mine { NMHDR h; char after[20]; void *p; };

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_NCCREATE: { CREATESTRUCTW *c = (void *)b; CHECK(c->lpCreateParams == (void *)0x1234 && !wcscmp(c->lpszClass, L"parts") && !wcscmp(c->lpszName, L"Parts") && c->cx == 500 && c->hInstance == GetModuleHandleA(0)); break; }
    case WM_MEASUREITEM: { MEASUREITEMSTRUCT *i = (void *)b; CHECK(i->CtlType == ODT_LISTBOX && i->CtlID == 7 && a == 7); i->itemHeight = 31; measured++; return TRUE; }
    case WM_DRAWITEM: { DRAWITEMSTRUCT *i = (void *)b; CHECK(i->hwndItem == list && i->CtlID == 7 && i->hDC && i->rcItem.bottom - i->rcItem.top == 31 && i->itemData == 1000 + i->itemID); drawn++; return TRUE; }
    case WM_DELETEITEM: { DELETEITEMSTRUCT *i = (void *)b; CHECK(i->hwndItem == list && i->itemData >= 1000); deleted++; return TRUE; }
    case WM_WINDOWPOSCHANGING: { WINDOWPOS *p = (void *)b; CHECK(p->hwnd == h); if (p->cx == 777) { p->cx = 640; moved++; } break; }
    case WM_COPYDATA: { COPYDATASTRUCT *c = (void *)b; CHECK(c->dwData == 9 && c->cbData == 6 && !strcmp(c->lpData, "hello")); copied++; return 5; }
    case WM_NOTIFY: { NMHDR *n = (void *)b;
        if (n->code == TVN_GETDISPINFOW) { NMTVDISPINFOW *d = (void *)b; CHECK(n->hwndFrom == tree && n->idFrom == 5 && d->item.lParam == 88 && d->item.cchTextMax > 10); wcscpy(d->item.pszText, L"asked for"); asked++; return 0; }
        if (n->code == TVN_SELCHANGEDW) { NMTREEVIEWW *t = (void *)b; picked = t->itemNew.hItem; told++; CHECK(t->itemNew.lParam == 77 || t->itemNew.lParam == 88); return 0; }
        if (n->code == 12345) { struct mine *x = (void *)b; CHECK(!strcmp(x->after, "behind it") && x->p == &wrong); x->after[0] = 'B'; return 99; }
        return 0; }
    }
    return DefWindowProcW(h, m, a, b);
}
// on top of a window of Windows' own: what comes goes on to the one before
static LRESULT CALLBACK over(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == TVM_INSERTITEMW) { TVINSERTSTRUCTW *i = (void *)b; CHECK(i->hInsertAfter == TVI_LAST && i->item.lParam); got++; }
    if (m == WM_WINDOWPOSCHANGING) CHECK(((WINDOWPOS *)b)->hwnd == h);
    return CallWindowProcW(was, h, m, a, b);
}
static LRESULT CALLBACK listproc(HWND h, UINT m, WPARAM a, LPARAM b) { if (m == WM_APP) return 21; return CallWindowProcW(of_list, h, m, a, b); }
static LRESULT CALLBACK more(HWND h, UINT m, WPARAM a, LPARAM b, UINT_PTR id, DWORD_PTR data) { if (m == WM_APP + 2) return id * 100 + data; if (m == WM_SETTEXT) { CHECK(!wcscmp((WCHAR *)b, L"over the top")); filtered++; } return DefSubclassProc(h, m, a, b); }
static LRESULT CALLBACK cbt(int code, WPARAM a, LPARAM b) { if (code == HCBT_CREATEWND) { CBT_CREATEWNDW *c = (void *)b; CHECK(c->lpcs->cx == 33 || c->lpcs->cx == 44); hooked++; if (c->lpcs->cx == 44) return 1; } return CallNextHookEx(0, code, a, b); }
static LRESULT CALLBACK taken(int code, WPARAM a, LPARAM b) { MSG *m = (void *)b; if (m->message == WM_APP + 5) { CHECK(m->wParam == 3 && m->hwnd == top); m->wParam = 4; } return CallNextHookEx(0, code, a, b); }
static INT_PTR CALLBACK dlg(HWND h, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_INITDIALOG) { CHECK(b == 55); SetWindowLongPtrW(h, DWLP_USER, 66); CHECK(GetWindowLongPtrW(h, DWLP_DLGPROC) == (LONG_PTR)dlg); return TRUE; }
    if (m == WM_APP) { CHECK(GetWindowLongPtrW(h, DWLP_USER) == 66); SetWindowLongPtrW(h, DWLP_MSGRESULT, -7); return TRUE; }
    return FALSE;
}
static HTREEITEM row(const WCHAR *t, LPARAM v) { TVINSERTSTRUCTW i = {0}; i.hParent = TVI_ROOT; i.hInsertAfter = TVI_LAST; i.item.mask = TVIF_TEXT | TVIF_PARAM; i.item.pszText = (WCHAR *)t; i.item.lParam = v; return (HTREEITEM)SendMessageW(tree, TVM_INSERTITEMW, 0, (LPARAM)&i); }

int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); HINSTANCE inst = GetModuleHandleA(0); INITCOMMONCONTROLSEX ic = {sizeof ic, ICC_TREEVIEW_CLASSES | ICC_BAR_CLASSES}; InitCommonControlsEx(&ic);
    WNDCLASSEXW c = {sizeof c}; c.lpfnWndProc = proc; c.hInstance = inst; c.lpszClassName = L"parts"; c.cbClsExtra = 8; c.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1); CHECK(RegisterClassExW(&c));
    WNDCLASSEXW r = {sizeof r}; CHECK(GetClassInfoExW(inst, L"parts", &r) && r.lpfnWndProc == proc && !wcscmp(r.lpszClassName, L"parts") && r.cbClsExtra == 8);
    top = CreateWindowExW(0, L"parts", L"Parts", WS_OVERLAPPEDWINDOW, 50, 50, 500, 400, 0, 0, inst, (void *)0x1234); CHECK(top);
    CHECK((WNDPROC)GetWindowLongPtrW(top, GWLP_WNDPROC) == proc && (WNDPROC)GetClassLongPtrW(top, GCLP_WNDPROC) == proc);

    printf("a list its owner draws\n");
    list = CreateWindowExW(0, L"LISTBOX", 0, WS_CHILD | WS_VISIBLE | LBS_OWNERDRAWFIXED, 5, 5, 100, 120, top, (HMENU)7, inst, 0); CHECK(measured == 1);
    for (int i = 0; i < 3; i++) CHECK(SendMessageW(list, LB_ADDSTRING, 0, 1000 + i) == i); CHECK(SendMessageW(list, LB_GETITEMHEIGHT, 0, 0) == 31 && SendMessageW(list, LB_GETITEMDATA, 1, 0) == 1001); ULONG_PTR v[2] = {0, 0x5a5a5a5a}; SendMessageW(list, LB_GETTEXT, 2, (LPARAM)v); CHECK(v[0] == 1002 && v[1] == 0x5a5a5a5a);
    ShowWindow(top, SW_SHOW); UpdateWindow(top); CHECK(drawn >= 3);

    printf("a tree, with a procedure on top\n");
    tree = CreateWindowExW(0, WC_TREEVIEWW, 0, WS_CHILD | WS_VISIBLE, 110, 5, 150, 120, top, (HMENU)5, inst, 0); was = (WNDPROC)SetWindowLongPtrW(tree, GWLP_WNDPROC, (LONG_PTR)over); CHECK(was && was != over && (WNDPROC)GetWindowLongPtrW(tree, GWLP_WNDPROC) == over);
    HTREEITEM a = row(L"first", 77), b = row(LPSTR_TEXTCALLBACKW, 88); CHECK(a && b && a != b && got == 2);
    TVITEMW t = {0}; WCHAR w[40]; t.mask = TVIF_TEXT | TVIF_PARAM | TVIF_STATE; t.hItem = a; t.pszText = w; t.cchTextMax = 40; CHECK(SendMessageW(tree, TVM_GETITEMW, 0, (LPARAM)&t) && t.lParam == 77 && !wcscmp(w, L"first") && t.pszText == w);
    SendMessageW(tree, TVM_SELECTITEM, TVGN_CARET, (LPARAM)b); CHECK(told == 1 && picked == b); t.hItem = b; CHECK(SendMessageW(tree, TVM_GETITEMW, 0, (LPARAM)&t) && asked && !wcscmp(w, L"asked for") && t.lParam == 88);
    RECT q[2]; memset(q, 0x11, sizeof q); *(HTREEITEM *)q = b; CHECK(SendMessageW(tree, TVM_GETITEMRECT, TRUE, (LPARAM)q) && q[0].top > 0 && q[0].bottom > q[0].top && q[0].right > q[0].left && q[1].left == 0x11111111);
    TVHITTESTINFO hit = {{(q[0].left + q[0].right) / 2, q[0].top + 3}}; CHECK((HTREEITEM)SendMessageW(tree, TVM_HITTEST, 0, (LPARAM)&hit) == b && hit.hItem == b && hit.flags == TVHT_ONITEMLABEL);
    CHECK(was(tree, TVM_GETCOUNT, 0, 0) == 2); SetWindowLongPtrW(tree, GWLP_WNDPROC, (LONG_PTR)was); CHECK(SendMessageW(tree, TVM_GETCOUNT, 0, 0) == 2);

    printf("a class made out of another\n");
    WNDCLASSW k; CHECK(GetClassInfoW(0, L"EDIT", &k)); of_list = k.lpfnWndProc; k.lpfnWndProc = listproc; k.hInstance = inst; k.lpszClassName = L"my edit"; CHECK(RegisterClassW(&k));
    edit = CreateWindowExA(0, "my edit", "abc", WS_CHILD | WS_VISIBLE, 5, 130, 100, 24, top, (HMENU)8, inst, 0); char s[40]; CHECK(edit && GetWindowTextA(edit, s, 40) == 3 && !strcmp(s, "abc") && SendMessageA(edit, WM_APP, 0, 0) == 21); SendMessageA(edit, EM_SETSEL, 1, 2); SendMessageA(edit, EM_REPLACESEL, 0, (LPARAM)"XY"); DWORD f, l; SendMessageA(edit, EM_GETSEL, (WPARAM)&f, (LPARAM)&l); CHECK(GetWindowTextA(edit, s, 40) == 4 && !strcmp(s, "aXYc") && f == 3 && l == 3);
    CHECK(SetWindowSubclass(edit, more, 3, 4) && SendMessageW(edit, WM_APP + 2, 0, 0) == 304); SetWindowTextW(edit, L"over the top"); CHECK(filtered == 1 && GetWindowTextA(edit, s, 40) == 12); DWORD_PTR d = 0; CHECK(GetWindowSubclass(edit, more, 3, &d) && d == 4); CHECK(RemoveWindowSubclass(edit, more, 3) && SendMessageW(edit, WM_APP + 2, 0, 0) != 304);

    printf("tips, and a field with a list\n");
    tip = CreateWindowExW(0, TOOLTIPS_CLASSW, 0, WS_POPUP, 0, 0, 0, 0, top, 0, inst, 0); TTTOOLINFOW ti = {0}; ti.cbSize = sizeof ti; ti.hwnd = top; ti.uId = 3; ti.lpszText = L"a tip"; SetRect(&ti.rect, 1, 2, 3, 4); CHECK(SendMessageW(tip, TTM_ADDTOOLW, 0, (LPARAM)&ti) && SendMessageW(tip, TTM_GETTOOLCOUNT, 0, 0) == 1); SendMessageW(tip, TTM_DELTOOLW, 0, (LPARAM)&ti); CHECK(SendMessageW(tip, TTM_GETTOOLCOUNT, 0, 0) == 0);
    combo = CreateWindowExW(0, L"COMBOBOX", 0, WS_CHILD | WS_VISIBLE | CBS_DROPDOWN, 110, 130, 100, 100, top, (HMENU)9, inst, 0); COMBOBOXINFO ci = {sizeof ci}; CHECK(GetComboBoxInfo(combo, &ci) && ci.hwndCombo == combo && IsWindow(ci.hwndItem) && IsWindow(ci.hwndList));

    printf("what goes in comes out\n");
    SetWindowPos(top, HWND_TOP, 0, 0, 777, 400, SWP_NOMOVE); RECT wr; GetWindowRect(top, &wr); CHECK(moved == 1 && wr.right - wr.left == 640);
    COPYDATASTRUCT cd = {9, 6, "hello"}; CHECK(SendMessageW(top, WM_COPYDATA, 0, (LPARAM)&cd) == 5 && copied == 1);
    struct mine x = {{top, 1, 12345}, "behind it", &wrong}; CHECK(SendMessageW(top, WM_NOTIFY, 1, (LPARAM)&x) == 99 && !strcmp(x.after, "Behind it"));
    HMENU m = CreatePopupMenu(); MENUITEMINFOW mi = {sizeof mi}; mi.fMask = MIIM_ID | MIIM_STRING | MIIM_DATA; mi.wID = 12; mi.dwItemData = 345; mi.dwTypeData = L"&Item"; CHECK(InsertMenuItemW(m, 0, TRUE, &mi)); memset(&mi, 0, sizeof mi); mi.cbSize = sizeof mi; mi.fMask = MIIM_ID | MIIM_STRING | MIIM_DATA; mi.dwTypeData = w; mi.cch = 40; CHECK(GetMenuItemInfoW(m, 0, TRUE, &mi) && mi.wID == 12 && mi.dwItemData == 345 && mi.cch == 5 && !wcscmp(w, L"&Item")); DestroyMenu(m);
    wsprintfA(s, "%d %s %c %lu", -3, "ab", 'z', 7ul); CHECK(!strcmp(s, "-3 ab z 7"));
    BITMAPINFO bi = {{sizeof bi.bmiHeader, 8, -4, 1, 32}}; void *bits = 0; HBITMAP bm = CreateDIBSection(0, &bi, 0, &bits, 0, 0); BITMAP bp; DIBSECTION ds; CHECK(bm && bits && GetObjectA(bm, sizeof bp, &bp) == sizeof bp && bp.bmWidth == 8 && bp.bmBits == bits && GetObjectA(bm, sizeof ds, &ds) == sizeof ds && ds.dsBmih.biWidth == 8 && ds.dsBm.bmBits == bits);
    HBRUSH br = CreateSolidBrush(RGB(1, 2, 3)); LOGBRUSH lb; CHECK(GetObjectW(br, sizeof lb, &lb) == sizeof lb && lb.lbColor == RGB(1, 2, 3)); ICONINFO ii = {TRUE, 0, 0, bm, bm}; HICON ic2 = CreateIconIndirect(&ii); ICONINFO io; CHECK(ic2 && GetIconInfo(ic2, &io) && io.fIcon && io.hbmColor && io.hbmMask); DestroyIcon(ic2);

    printf("hooks\n");
    HHOOK hk = SetWindowsHookExW(WH_CBT, cbt, 0, GetCurrentThreadId()); own = CreateWindowExW(0, L"STATIC", 0, WS_CHILD, 0, 0, 33, 5, top, 0, inst, 0); CHECK(own && hooked == 1); CHECK(!CreateWindowExW(0, L"STATIC", 0, WS_CHILD, 0, 0, 44, 5, top, 0, inst, 0) && hooked == 2); UnhookWindowsHookEx(hk);
    hk = SetWindowsHookExW(WH_GETMESSAGE, taken, 0, GetCurrentThreadId()); PostMessageW(top, WM_APP + 5, 3, 0); MSG g; CHECK(PeekMessageW(&g, top, WM_APP + 5, WM_APP + 5, PM_REMOVE) && g.wParam == 4); UnhookWindowsHookEx(hk);

    printf("a dialog made in memory\n");
    WORD tpl[40] = {0}; DLGTEMPLATE *dt = (void *)tpl; dt->style = WS_POPUP | WS_CAPTION; dt->cx = 100; dt->cy = 50; HWND dh = CreateDialogIndirectParamW(inst, dt, top, dlg, 55); CHECK(dh && SendMessageW(dh, WM_APP, 0, 0) == -7 && (DLGPROC)GetWindowLongPtrW(dh, DWLP_DLGPROC) == dlg); DestroyWindow(dh);
    SendMessageW(list, LB_RESETCONTENT, 0, 0); DestroyWindow(top);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 0;
}
