// The bigger parts of windows together, as a program with files has them: a row of buttons, tabs, a list with columns and its pictures. First it checks
// what they answer; then use.py uses them.
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <commctrl.h>
#include <stdio.h>
#include <stdlib.h>
static int wrong; static HWND top, bar, tab, list, status, many; static HIMAGELIST small, big; static WCHAR renamed[64]; static int asked, sorted = -1, down = 1;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
struct file { const WCHAR *name; int size; const WCHAR *kind; int picture; } files[] = { { L"Cabin", 0, L"Folder", 0 }, { L"River", 0, L"Folder", 0 }, { L"River house.skt", 214, L"Sketch", 1 }, { L"Notes for the porch roof.txt", 3, L"Text", 2 }, { L"Kitchen.skt", 1820, L"Sketch", 1 }, { L"Budget.txt", 12, L"Text", 2 }, { L"Garage door.skt", 96, L"Sketch", 1 }, { L"Attic.skt", 410, L"Sketch", 1 } };
enum { FILES = sizeof files / sizeof files[0] };

// pictures made here: a folder, a sketch, a sheet
static void picture(HDC d, int kind, int z) {
    HBRUSH b; HPEN none = (HPEN)GetStockObject(NULL_PEN); SelectObject(d, none); int u = z / 16;
    if (kind == 0) { b = CreateSolidBrush(RGB(214, 150, 24)); SelectObject(d, b); RoundRect(d, u, 2 * u, 8 * u, 8 * u, 2 * u, 2 * u); SelectObject(d, GetStockObject(NULL_BRUSH)); DeleteObject(b); b = CreateSolidBrush(RGB(252, 190, 50)); SelectObject(d, b); RoundRect(d, u, 4 * u, 15 * u + 1, 14 * u + 1, 2 * u, 2 * u); }
    else if (kind == 1) { b = CreateSolidBrush(RGB(38, 120, 190)); SelectObject(d, b); RoundRect(d, u, u, 15 * u + 1, 15 * u + 1, 5 * u, 5 * u); SelectObject(d, GetStockObject(NULL_BRUSH)); DeleteObject(b); b = CreateSolidBrush(RGB(250, 250, 250)); SelectObject(d, b); POINT p[3] = { { 8 * u, 4 * u }, { 12 * u, 11 * u }, { 4 * u, 11 * u } }; Polygon(d, p, 3); }
    else { b = CreateSolidBrush(RGB(236, 236, 240)); SelectObject(d, b); RoundRect(d, 3 * u, u, 13 * u + 1, 15 * u + 1, 2 * u, 2 * u); SelectObject(d, GetStockObject(NULL_BRUSH)); DeleteObject(b); b = CreateSolidBrush(RGB(150, 150, 160)); for (int i = 0; i < 4; i++) { RECT r = { 5 * u, (4 + i * 2) * u + i * u / 2, (i == 3 ? 9 : 11) * u, (4 + i * 2) * u + i * u / 2 + (u > 1 ? u : 1) }; FillRect(d, &r, b); } SelectObject(d, GetStockObject(NULL_BRUSH)); }
    SelectObject(d, GetStockObject(NULL_BRUSH)); DeleteObject(b);
}
static HIMAGELIST pictures(int z) {
    HIMAGELIST l = ImageList_Create(z, z, ILC_COLOR32 | ILC_MASK, 3, 0); HDC s = GetDC(0), d = CreateCompatibleDC(s);
    for (int k = 0; k < 3; k++) { HBITMAP b = CreateCompatibleBitmap(s, z, z), was = SelectObject(d, b); RECT r = { 0, 0, z, z }; HBRUSH m = CreateSolidBrush(RGB(255, 0, 255)); FillRect(d, &r, m); DeleteObject(m); picture(d, k, z); SelectObject(d, was); CHECK(ImageList_AddMasked(l, b, RGB(255, 0, 255)) == k); DeleteObject(b); }
    DeleteDC(d); ReleaseDC(0, s); return l;
}
static int CALLBACK compare(LPARAM a, LPARAM b, LPARAM by) { struct file *x = &files[a], *y = &files[b]; int r = by % 10 == 1 ? x->size - y->size : by % 10 == 2 ? lstrcmpiW(x->kind, y->kind) : lstrcmpiW(x->name, y->name); return by >= 10 ? -r : r; }
static void sort_by(int c) {
    down = c == sorted ? !down : 0; sorted = c; CHECK(ListView_SortItems(list, compare, c + down * 10)); HWND h = ListView_GetHeader(list);
    for (int i = 0; i < 3; i++) { HDITEMW x = { HDI_FORMAT }; Header_GetItem(h, i, &x); x.fmt &= ~(HDF_SORTUP | HDF_SORTDOWN); if (i == c) x.fmt |= down ? HDF_SORTDOWN : HDF_SORTUP; Header_SetItem(h, i, &x); }
    WCHAR t[64]; ListView_GetItemText(list, 0, 0, t, 64); printf("sorted by %d %s, first %ls\n", c, down ? "down" : "up", t);
}
static void place(void) { RECT r, b, s; GetClientRect(top, &r); SendMessageW(bar, TB_AUTOSIZE, 0, 0); SendMessageW(status, WM_SIZE, 0, 0); GetWindowRect(bar, &b); GetWindowRect(status, &s); int y = b.bottom - b.top; r.top = y; r.bottom -= s.bottom - s.top; InflateRect(&r, -10, -10); MoveWindow(tab, r.left, r.top, r.right - r.left, r.bottom - r.top, TRUE); TabCtrl_AdjustRect(tab, FALSE, &r); SetWindowPos(list, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, 0); SetWindowPos(many, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, 0); }

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_SIZE: if (many) place(); return 0;
    case WM_COMMAND: if ((HWND)b == bar) { printf("command %d\n", LOWORD(a)); if (LOWORD(a) >= 20 && LOWORD(a) < 24) { static const DWORD v[] = { LV_VIEW_DETAILS, LV_VIEW_LIST, LV_VIEW_ICON, LV_VIEW_SMALLICON }; CHECK(ListView_SetView(list, v[LOWORD(a) - 20]) == 1); } } return 0;
    case WM_NOTIFY: { NMHDR *n = (NMHDR *)b;
        if (n->code == TBN_DROPDOWN) { NMTOOLBARW *t = (NMTOOLBARW *)b; printf("drop down %d\n", t->iItem); return TBDDRET_DEFAULT; }
        if (n->code == TBN_GETINFOTIPW) { NMTBGETINFOTIPW *t = (NMTBGETINFOTIPW *)b; if (t->iItem == 10) lstrcpynW(t->pszText, L"Makes an empty sketch", t->cchTextMax); return 0; }
        if (n->code == TTN_GETDISPINFOW) { NMTTDISPINFOW *t = (NMTTDISPINFOW *)b; if (n->idFrom == 11) lstrcpyW(t->szText, L"Opens one you have"); return 0; }
        if (n->hwndFrom == tab && n->code == TCN_SELCHANGE) { int i = TabCtrl_GetCurSel(tab); printf("tab %d\n", i); ShowWindow(list, i == 0 ? SW_SHOW : SW_HIDE); ShowWindow(many, i == 1 ? SW_SHOW : SW_HIDE); return 0; }
        if (n->hwndFrom == many && n->code == LVN_GETDISPINFOW) { LVITEMW *i = &((NMLVDISPINFOW *)b)->item; asked++; if (i->mask & LVIF_TEXT) { if (i->iSubItem) wsprintfW(i->pszText, L"%d KB", i->iItem % 977); else wsprintfW(i->pszText, L"Row %d", i->iItem + 1); } if (i->mask & LVIF_IMAGE) i->iImage = i->iItem % 3; return 0; }
        if (n->hwndFrom != list) return 0;
        if (n->code == LVN_GETDISPINFOW) { LVITEMW *i = &((NMLVDISPINFOW *)b)->item; if (i->mask & LVIF_TEXT && i->iSubItem == 2) lstrcpynW(i->pszText, files[i->lParam].kind, i->cchTextMax); return 0; }
        if (n->code == LVN_COLUMNCLICK) { sort_by(((NMLISTVIEW *)b)->iSubItem); return 0; }
        if (n->code == LVN_ITEMCHANGED) { NMLISTVIEW *l = (NMLISTVIEW *)b; if (l->uChanged & LVIF_STATE && (l->uNewState ^ l->uOldState) & LVIS_SELECTED) printf("%s %d\n", l->uNewState & LVIS_SELECTED ? "picked" : "left", l->iItem); if ((l->uNewState ^ l->uOldState) & LVIS_STATEIMAGEMASK && l->uOldState & LVIS_STATEIMAGEMASK) printf("check %d %d\n", l->iItem, ListView_GetCheckState(list, l->iItem)); return 0; }
        if (n->code == LVN_ITEMACTIVATE) { printf("open %d\n", ((NMITEMACTIVATE *)b)->iItem); return 0; }
        if (n->code == NM_RCLICK) { printf("right %d\n", ((NMITEMACTIVATE *)b)->iItem); return 1; }
        if (n->code == LVN_BEGINDRAG) { printf("drag %d\n", ((NMLISTVIEW *)b)->iItem); return 0; }
        if (n->code == LVN_ENDLABELEDITW) { LVITEMW *i = &((NMLVDISPINFOW *)b)->item; if (!i->pszText) { printf("not renamed\n"); return 0; } lstrcpynW(renamed, i->pszText, 64); files[i->lParam].name = renamed; printf("renamed %ls\n", renamed); return TRUE; }
        // the biggest is written in another color
        if (n->code == NM_CUSTOMDRAW) { NMLVCUSTOMDRAW *c = (NMLVCUSTOMDRAW *)b; if (c->nmcd.dwDrawStage == CDDS_PREPAINT) return CDRF_NOTIFYITEMDRAW; if (c->nmcd.dwDrawStage == CDDS_ITEMPREPAINT) return CDRF_NOTIFYSUBITEMDRAW; if (c->nmcd.dwDrawStage == (CDDS_ITEMPREPAINT | CDDS_SUBITEM)) { c->clrText = c->iSubItem == 1 && files[c->nmcd.lItemlParam].size > 1000 ? RGB(255, 130, 60) : CLR_DEFAULT; return CDRF_DODEFAULT; } }
        return 0; }
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, m, a, b);
}
static void column(HWND l, int i, const WCHAR *t, int cx, int fmt) { LVCOLUMNW c = { LVCF_TEXT | LVCF_WIDTH | LVCF_FMT | LVCF_SUBITEM, fmt, cx, (WCHAR *)t, 0, i }; CHECK(ListView_InsertColumn(l, i, &c) == i); }

static void buttons(HINSTANCE inst) {
    bar = CreateWindowExW(0, TOOLBARCLASSNAMEW, 0, WS_CHILD | WS_VISIBLE | TBSTYLE_FLAT | TBSTYLE_LIST | TBSTYLE_TOOLTIPS, 0, 0, 0, 0, top, (HMENU)1, inst, 0); CHECK(bar); SendMessageW(bar, TB_BUTTONSTRUCTSIZE, sizeof(TBBUTTON), 0); SendMessageW(bar, TB_SETEXTENDEDSTYLE, 0, TBSTYLE_EX_MIXEDBUTTONS | TBSTYLE_EX_DRAWDDARROWS);
    TBADDBITMAP s = { HINST_COMMCTRL, IDB_STD_SMALL_COLOR }, v = { HINST_COMMCTRL, IDB_VIEW_SMALL_COLOR }; int std = SendMessageW(bar, TB_ADDBITMAP, 0, (LPARAM)&s), views = SendMessageW(bar, TB_ADDBITMAP, 0, (LPARAM)&v); CHECK(std == 0 && views == 15);
    TBBUTTON b[] = { { std + STD_FILENEW, 10, TBSTATE_ENABLED, BTNS_AUTOSIZE | BTNS_SHOWTEXT, {0}, 0, (INT_PTR)L"New" }, { std + STD_FILEOPEN, 11, TBSTATE_ENABLED, BTNS_AUTOSIZE | BTNS_DROPDOWN, {0}, 0, 0 }, { std + STD_FILESAVE, 12, TBSTATE_ENABLED, 0, {0}, 0, (INT_PTR)L"Save" }, { 0, 0, 0, BTNS_SEP }, { std + STD_CUT, 13, 0, 0 }, { std + STD_COPY, 14, TBSTATE_ENABLED, 0 }, { std + STD_PASTE, 15, TBSTATE_ENABLED, 0 }, { std + STD_UNDO, 16, TBSTATE_ENABLED, 0 }, { std + STD_DELETE, 17, TBSTATE_ENABLED, 0 }, { std + STD_PRINT, 18, TBSTATE_ENABLED, 0 }, { std + STD_FIND, 19, TBSTATE_ENABLED, 0 }, { 0, 0, 0, BTNS_SEP },
        { views + VIEW_DETAILS, 20, TBSTATE_ENABLED | TBSTATE_CHECKED, BTNS_CHECKGROUP }, { views + VIEW_LIST, 21, TBSTATE_ENABLED, BTNS_CHECKGROUP }, { views + VIEW_LARGEICONS, 22, TBSTATE_ENABLED, BTNS_CHECKGROUP }, { views + VIEW_SMALLICONS, 23, TBSTATE_ENABLED, BTNS_CHECKGROUP } };
    CHECK(SendMessageW(bar, TB_ADDBUTTONSW, 16, (LPARAM)b) && SendMessageW(bar, TB_BUTTONCOUNT, 0, 0) == 16 && SendMessageW(bar, TB_COMMANDTOINDEX, 14, 0) == 5 && SendMessageW(bar, TB_COMMANDTOINDEX, 99, 0) == -1);
    TBBUTTON g = {0}; CHECK(SendMessageW(bar, TB_GETBUTTON, 1, (LPARAM)&g) && g.idCommand == 11 && g.iBitmap == STD_FILEOPEN && g.fsStyle == (BTNS_AUTOSIZE | BTNS_DROPDOWN)); CHECK(!SendMessageW(bar, TB_ISBUTTONENABLED, 13, 0) && SendMessageW(bar, TB_ISBUTTONENABLED, 14, 0)); CHECK(SendMessageW(bar, TB_ENABLEBUTTON, 14, FALSE) && SendMessageW(bar, TB_GETSTATE, 14, 0) == 0 && SendMessageW(bar, TB_ENABLEBUTTON, 14, TRUE));
    SendMessageW(bar, TB_CHECKBUTTON, 22, TRUE); CHECK(SendMessageW(bar, TB_ISBUTTONCHECKED, 22, 0) && !SendMessageW(bar, TB_ISBUTTONCHECKED, 20, 0)); SendMessageW(bar, TB_CHECKBUTTON, 20, TRUE); CHECK(!SendMessageW(bar, TB_ISBUTTONCHECKED, 22, 0));
    RECT x, y; CHECK(SendMessageW(bar, TB_GETITEMRECT, 0, (LPARAM)&x) && SendMessageW(bar, TB_GETRECT, 11, (LPARAM)&y) && x.right == y.left && x.top == y.top && x.right - x.left > y.right - y.left - 30); POINT p = { (y.left + y.right) / 2, y.top + 3 }; CHECK(SendMessageW(bar, TB_HITTEST, 0, (LPARAM)&p) == 1);
    WCHAR t[20]; TBBUTTONINFOW i = { sizeof i, TBIF_TEXT | TBIF_STATE | TBIF_COMMAND }; i.pszText = t; i.cchText = 20; CHECK(SendMessageW(bar, TB_GETBUTTONINFOW, 10, (LPARAM)&i) == 0 && !lstrcmpW(t, L"New") && i.idCommand == 10 && i.fsState == TBSTATE_ENABLED);
}
static void tabs(HINSTANCE inst) {
    tab = CreateWindowExW(0, WC_TABCONTROLW, 0, WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 0, 0, 400, 300, top, (HMENU)2, inst, 0); const WCHAR *n[] = { L"Sketches", L"A million rows", L"&Shared" };
    for (int k = 0; k < 3; k++) { TCITEMW i = { TCIF_TEXT | TCIF_PARAM }; i.pszText = (WCHAR *)n[k]; i.lParam = k + 5; CHECK(TabCtrl_InsertItem(tab, k, &i) == k); } WCHAR t[20]; TCITEMW i = { TCIF_TEXT | TCIF_PARAM }; i.pszText = t; i.cchTextMax = 20; CHECK(TabCtrl_GetItem(tab, 1, &i) && i.lParam == 6 && !lstrcmpW(t, L"A million rows") && TabCtrl_GetItemCount(tab) == 3 && TabCtrl_GetCurSel(tab) == 0);
    CHECK(TabCtrl_SetCurSel(tab, 2) == 0 && TabCtrl_GetCurSel(tab) == 2); TabCtrl_SetCurSel(tab, 0); RECT r = { 0, 0, 400, 300 }, q, w; TabCtrl_AdjustRect(tab, FALSE, &r); CHECK(r.top > 15 && r.left > 0 && r.bottom < 300); TabCtrl_AdjustRect(tab, TRUE, &r); CHECK(r.left == 0 && r.top == 0 && r.right == 400 && r.bottom == 300); CHECK(TabCtrl_GetItemRect(tab, 0, &q) && TabCtrl_GetItemRect(tab, 1, &w) && q.right == w.left && w.right - w.left > q.right - q.left); TCHITTESTINFO x = { { w.left + 20, w.top + 5 } }; CHECK(TabCtrl_HitTest(tab, &x) == 1 && x.flags & TCHT_ONITEM);
}
static void lists(HINSTANCE inst) {
    list = CreateWindowExW(0, WC_LISTVIEWW, 0, WS_CHILD | WS_VISIBLE | WS_TABSTOP | LVS_REPORT | LVS_EDITLABELS | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS, 0, 0, 500, 300, top, (HMENU)3, inst, 0); ListView_SetExtendedListViewStyle(list, LVS_EX_FULLROWSELECT | LVS_EX_HEADERDRAGDROP | LVS_EX_CHECKBOXES); CHECK(ListView_GetExtendedListViewStyle(list) == (LVS_EX_FULLROWSELECT | LVS_EX_HEADERDRAGDROP | LVS_EX_CHECKBOXES));
    ListView_SetImageList(list, small, LVSIL_SMALL); ListView_SetImageList(list, big, LVSIL_NORMAL); CHECK(ListView_GetImageList(list, LVSIL_SMALL) == small); column(list, 0, L"Name", 260, LVCFMT_LEFT); column(list, 1, L"Size", 100, LVCFMT_RIGHT); column(list, 2, L"Kind", 120, LVCFMT_LEFT); CHECK(Header_GetItemCount(ListView_GetHeader(list)) == 3);
    for (int k = 0; k < FILES; k++) { LVITEMW i = { LVIF_TEXT | LVIF_IMAGE | LVIF_PARAM, k }; i.pszText = (WCHAR *)files[k].name; i.iImage = files[k].picture; i.lParam = k; CHECK(ListView_InsertItem(list, &i) == k); WCHAR t[30]; wsprintfW(t, files[k].size ? L"%d KB" : L"", files[k].size); ListView_SetItemText(list, k, 1, t); ListView_SetItemText(list, k, 2, LPSTR_TEXTCALLBACKW); }
    WCHAR t[64]; CHECK(ListView_GetItemCount(list) == FILES); ListView_GetItemText(list, 2, 1, t, 64); CHECK(!lstrcmpW(t, L"214 KB")); ListView_GetItemText(list, 3, 2, t, 64); CHECK(!lstrcmpW(t, L"Text")); char s[64]; LVITEMA sa = {0}; sa.pszText = s; sa.cchTextMax = 64; SendMessageA(list, LVM_GETITEMTEXTA, 4, (LPARAM)&sa); CHECK(!strcmp(s, "Kitchen.skt"));
    LVFINDINFOW f = { LVFI_STRING, L"budget.TXT" }; CHECK(ListView_FindItem(list, -1, &f) == 5); f.flags = LVFI_PARAM; f.lParam = 6; CHECK(ListView_FindItem(list, -1, &f) == 6); f.flags = LVFI_PARTIAL | LVFI_STRING; f.psz = L"river"; CHECK(ListView_FindItem(list, 1, &f) == 2 && ListView_FindItem(list, 2, &f) == -1);
    ListView_SetItemState(list, 2, LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED); ListView_SetItemState(list, 4, LVIS_SELECTED, LVIS_SELECTED); CHECK(ListView_GetSelectedCount(list) == 2 && ListView_GetNextItem(list, -1, LVNI_SELECTED) == 2 && ListView_GetNextItem(list, 2, LVNI_SELECTED) == 4 && ListView_GetNextItem(list, 4, LVNI_SELECTED) == -1 && ListView_GetNextItem(list, -1, LVNI_FOCUSED) == 2); ListView_SetItemState(list, -1, 0, LVIS_SELECTED); CHECK(ListView_GetSelectedCount(list) == 0);
    ListView_SetCheckState(list, 3, TRUE); CHECK(ListView_GetCheckState(list, 3) == 1 && ListView_GetCheckState(list, 2) == 0); sort_by(0); CHECK(ListView_GetCheckState(list, 6 + 0) == 0); LVITEMW g = { LVIF_PARAM, 0 }; CHECK(ListView_GetItem(list, &g) && g.lParam == 7); f.flags = LVFI_PARAM; f.lParam = 3; int at = ListView_FindItem(list, -1, &f); CHECK(at > 0 && ListView_GetCheckState(list, at));
    RECT r, q; CHECK(ListView_GetItemRect(list, 1, &r, LVIR_BOUNDS) && ListView_GetItemRect(list, 2, &q, LVIR_LABEL) && r.bottom == q.top && q.left > r.left + 30 && r.right - r.left == 480); CHECK(ListView_GetSubItemRect(list, 1, 2, LVIR_BOUNDS, &q) && q.left == 360 && q.right == 480 && q.top == r.top); LVHITTESTINFO h = { { 400, r.top + 4 } }; CHECK(ListView_SubItemHitTest(list, &h) == 1 && h.iSubItem == 2 && h.iItem == 1);
    CHECK(ListView_SetColumnWidth(list, 2, LVSCW_AUTOSIZE_USEHEADER) && ListView_GetColumnWidth(list, 2) >= 120); ListView_SetColumnWidth(list, 2, 120); int o[3] = { 1, 0, 2 }, n[3]; CHECK(ListView_SetColumnOrderArray(list, 3, o) && ListView_GetColumnOrderArray(list, 3, n) && n[0] == 1 && n[1] == 0); o[0] = 0; o[1] = 1; ListView_SetColumnOrderArray(list, 3, o); LVCOLUMNW c = { LVCF_TEXT | LVCF_FMT | LVCF_WIDTH }; c.pszText = t; c.cchTextMax = 64; CHECK(ListView_GetColumn(list, 1, &c) && !lstrcmpW(t, L"Size") && c.fmt == LVCFMT_RIGHT && c.cx == 100);
    LVITEMW i = { LVIF_TEXT, 0 }; i.pszText = L"gone soon"; CHECK(ListView_InsertItem(list, &i) == 0 && ListView_GetItemCount(list) == FILES + 1 && ListView_DeleteItem(list, 0) && ListView_GetItemCount(list) == FILES);
    // one the program keeps itself
    many = CreateWindowExW(0, WC_LISTVIEWW, 0, WS_CHILD | LVS_REPORT | LVS_OWNERDATA | LVS_SHAREIMAGELISTS, 0, 0, 500, 300, top, (HMENU)4, inst, 0); ListView_SetExtendedListViewStyle(many, LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES); ListView_SetImageList(many, small, LVSIL_SMALL); column(many, 0, L"Name", 200, LVCFMT_LEFT); column(many, 1, L"Size", 90, LVCFMT_RIGHT); ListView_SetItemCountEx(many, 1000000, 0); CHECK(ListView_GetItemCount(many) == 1000000); ListView_GetItemText(many, 999999, 0, t, 64); CHECK(!lstrcmpW(t, L"Row 1000000")); CHECK(ListView_EnsureVisible(many, 500000, FALSE) && ListView_GetTopIndex(many) > 499900 && ListView_GetTopIndex(many) <= 500000 && asked < 50);
}
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); HINSTANCE inst = GetModuleHandleW(0); INITCOMMONCONTROLSEX ic = { sizeof ic, ICC_LISTVIEW_CLASSES | ICC_TAB_CLASSES | ICC_BAR_CLASSES }; InitCommonControlsEx(&ic); WNDCLASSW c = { 0, proc, 0, 0, inst, 0, LoadCursorW(0, (LPCWSTR)IDC_ARROW), (HBRUSH)(COLOR_BTNFACE + 1), 0, L"lists" }; RegisterClassW(&c);
    top = CreateWindowW(L"lists", L"Sketches", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 40, 40, 760, 560, 0, 0, inst, 0); small = pictures(16); big = pictures(48); buttons(inst); tabs(inst); lists(inst); status = CreateStatusWindowW(WS_CHILD | WS_VISIBLE, L"8 things", top, 5); place();
    ShowWindow(top, SW_SHOW); SetFocus(list); printf("%s\n", wrong ? "checked, NOT RIGHT" : "checked, all right"); MSG m; while (GetMessageW(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); return wrong ? 1 : 77;
}
