// Property pages: behind tabs with OK, Cancel and Apply, and as a wizard. It presses everything itself and answers for itself.
#include <windows.h>
#include <prsht.h>
#include <commctrl.h>
#include <stdio.h>
static int wrong = 0, step, applied, ended, active[3], left, made, gone, refused, heard; static HWND sheet, pages[3];
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d at step %d: %s (error %lu)\n", __LINE__, step, #x, GetLastError()); } } while (0)
// a page with a text and a box to type in, as a template in memory
#pragma pack(push, 2)
static struct page { DWORD style, ex; WORD n; short x, y, w, h; WORD menu, cls, title[8]; WORD size, font[13]; } tpl[3];
#pragma pack(pop)
static void make(struct page *p, const WCHAR *t, int w, int h) { memset(p, 0, sizeof *p); p->style = WS_CHILD | WS_DISABLED | WS_CAPTION | DS_SETFONT; p->w = w; p->h = h; wcscpy(p->title, t); p->size = 8; wcscpy(p->font, L"MS Shell Dlg"); }
static UINT CALLBACK about(HWND h, UINT m, PROPSHEETPAGEW *p) { if (m == PSPCB_CREATE) made++; if (m == PSPCB_RELEASE) gone++; CHECK(p->lParam >= 100); return 1; }
static int CALLBACK whole(HWND h, UINT m, LPARAM b) { if (m == PSCB_INITIALIZED) { heard++; CHECK(IsWindow(h)); } return 0; }
static INT_PTR CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    int me = GetWindowLongPtrW(h, DWLP_USER);
    if (m == WM_INITDIALOG) {
        PROPSHEETPAGEW *p = (void *)b; me = p->lParam - 100; SetWindowLongPtrW(h, DWLP_USER, me); pages[me] = h; sheet = GetParent(h); CHECK(p->dwSize == sizeof *p && p->pfnDlgProc == proc);
        CreateWindowW(L"STATIC", me ? L"The other page" : L"The first page", WS_CHILD | WS_VISIBLE, 14, 14, 200, 20, h, 0, 0, 0); CreateWindowExW(WS_EX_CLIENTEDGE, L"EDIT", L"Something", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 14, 44, 200, 26, h, (HMENU)5, 0, 0);
        return TRUE;
    }
    if (m == WM_NOTIFY) {
        PSHNOTIFY *n = (void *)b; CHECK(n->hdr.hwndFrom == sheet); LONG_PTR r = 0;
        if (n->hdr.code == PSN_SETACTIVE) { active[me]++; if (step >= 100) PropSheet_SetWizButtons(sheet, me == 0 ? PSWIZB_NEXT : PSWIZB_BACK | PSWIZB_FINISH); }
        if (n->hdr.code == PSN_KILLACTIVE) { left++; if (step == 3 && !refused) { refused = 1; r = TRUE; } }
        if (n->hdr.code == PSN_APPLY) { applied++; if (n->lParam) ended++; }
        SetWindowLongPtrW(h, DWLP_MSGRESULT, r); return TRUE;
    }
    return FALSE;
}
static void CALLBACK tick(HWND h, UINT m, UINT_PTR id, DWORD now) {
    if (!sheet || !IsWindowVisible(sheet)) return;
    step++;
    HWND apply = GetDlgItem(sheet, 0x3021), tabs = PropSheet_GetTabControl(sheet); WCHAR t[60];
    switch (step) {
    case 1: GetWindowTextW(sheet, t, 60); CHECK(!wcscmp(t, L"Sketches Properties") && TabCtrl_GetItemCount(tabs) == 2 && active[0] == 1 && PropSheet_GetCurrentPageHwnd(sheet) == pages[0] && IsWindowVisible(pages[0])); CHECK(apply && !IsWindowEnabled(apply)); PropSheet_Changed(sheet, pages[0]); CHECK(IsWindowEnabled(apply)); puts("look"); fflush(stdout); break;
    case 2: SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_APPLYNOW, 0); CHECK(applied == 1 && ended == 0 && !IsWindowEnabled(apply)); break;
    case 3: CHECK(!PropSheet_SetCurSel(sheet, 0, 1) && refused && PropSheet_GetCurrentPageHwnd(sheet) == pages[0]); step = 4; CHECK(PropSheet_SetCurSel(sheet, 0, 1) && IsWindowVisible(pages[1]) && !IsWindowVisible(pages[0]) && TabCtrl_GetCurSel(tabs) == 1 && active[1] == 1); break;
    case 5: GetWindowTextW(GetDlgItem(pages[1], 5), t, 60); CHECK(!wcscmp(t, L"Something")); puts("look again"); fflush(stdout); break;
    case 6: SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_OK, 0); CHECK(applied == 3 && ended == 2); break;
    case 101: CHECK(!tabs && IsWindowEnabled(GetDlgItem(sheet, 0x3024)) && !IsWindowEnabled(GetDlgItem(sheet, 0x3023))); puts("look wizard"); fflush(stdout); break;
    case 102: SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_NEXT, 0); CHECK(PropSheet_GetCurrentPageHwnd(sheet) == pages[1]); break;
    case 103: CHECK(IsWindowVisible(GetDlgItem(sheet, 0x3025)) && !IsWindowVisible(GetDlgItem(sheet, 0x3024))); SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_BACK, 0); CHECK(PropSheet_GetCurrentPageHwnd(sheet) == pages[0]); break;
    case 104: SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_NEXT, 0); SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_FINISH, 0); break;
    case 201: SendMessageW(sheet, PSM_PRESSBUTTON, PSBTN_CANCEL, 0); break;
    }
}
int main(void) {
    make(&tpl[0], L"First", 180, 100); make(&tpl[1], L"Other", 220, 130); SetTimer(0, 0, 700, tick);
    PROPSHEETPAGEW p[2] = { { sizeof *p, PSP_DLGINDIRECT | PSP_USECALLBACK }, { sizeof *p, PSP_DLGINDIRECT | PSP_USETITLE | PSP_USECALLBACK } };
    for (int i = 0; i < 2; i++) { p[i].pResource = (void *)&tpl[i]; p[i].pfnDlgProc = proc; p[i].lParam = 100 + i; p[i].pfnCallback = about; } p[1].pszTitle = L"Another one";
    PROPSHEETHEADERW h = { sizeof h, PSH_PROPSHEETPAGE | PSH_PROPTITLE | PSH_USECALLBACK }; h.pszCaption = L"Sketches"; h.nPages = 2; h.ppsp = p; h.pfnCallback = whole;
    CHECK(PropertySheetW(&h) == 1 && step == 6 && made == 2 && gone == 2 && heard == 1 && !IsWindow(sheet));
    // a wizard, out of pages that are made one by one
    step = 100; sheet = 0; memset(active, 0, sizeof active); HPROPSHEETPAGE q[2] = { CreatePropertySheetPageW(&p[0]), CreatePropertySheetPageW(&p[1]) }; CHECK(q[0] && q[1]);
    PROPSHEETHEADERW z = { sizeof z, PSH_WIZARD }; z.pszCaption = L"Wizard"; z.nPages = 2; z.phpage = q; CHECK(PropertySheetW(&z) == 1 && step == 104 && active[0] == 2 && active[1] == 2);
    step = 200; sheet = 0; CHECK(PropertySheetW(&h) == 0 && step == 201);
    if (!wrong) puts("ALL RIGHT"); else printf("%d WRONG\n", wrong);
    return wrong != 0;
}
