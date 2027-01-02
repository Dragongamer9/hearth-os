// Sliders, the two small arrows beside a number, and a strip with bands. First it checks what they answer; then use.py uses them.
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <commctrl.h>
#include <stdio.h>
static int wrong; static HWND top, strip, bar, address, look, volume, balance, part, up, off, field, more, hex, hexmore, turn;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
#define S(h, m, a, b) SendMessageW(h, m, (WPARAM)(a), (LPARAM)(b))
static const char *who(HWND h) { return h == volume ? "volume" : h == balance ? "balance" : h == part ? "part" : h == up ? "up" : h == more ? "more" : h == hexmore ? "hex" : h == turn ? "turn" : "?"; }
static void place(const char *n, HWND h, RECT r) { MapWindowPoints(h, top, (POINT *)&r, 2); printf("%s at %ld %ld %ld %ld\n", n, r.left, r.top, r.right, r.bottom); }
static void knob(HWND h) { RECT r; S(h, TBM_GETTHUMBRECT, 0, &r); char n[30]; sprintf(n, "knob %s", who(h)); place(n, h, r); }
static void bands(void) { for (int i = 0; i < (int)S(strip, RB_GETBANDCOUNT, 0, 0); i++) { RECT r; REBARBANDINFOW b = { sizeof b, RBBIM_ID }; S(strip, RB_GETBANDINFOW, i, &b); S(strip, RB_GETRECT, i, &r); char n[30]; sprintf(n, "band %d", b.wID); place(n, strip, r); } printf("rows %d\n", (int)S(strip, RB_GETROWCOUNT, 0, 0)); }

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_SIZE: if (strip) S(strip, WM_SIZE, 0, 0); return 0;
    case WM_COMMAND: if ((HWND)b == bar) printf("command %d\n", LOWORD(a)); return 0;
    case WM_HSCROLL: case WM_VSCROLL: { HWND w = (HWND)b; if (w == more || w == hexmore || w == turn) { if (LOWORD(a) == SB_THUMBPOSITION) printf("%s is %d\n", who(w), (int)S(w, UDM_GETPOS32, 0, 0)); else printf("%s done\n", who(w)); return 0; }
        static const char *n[] = { "less", "more", "page less", "page more", "put", "drag", "first", "last", "done" }; int p = S(w, TBM_GETPOS, 0, 0); if (LOWORD(a) == TB_THUMBTRACK || LOWORD(a) == TB_THUMBPOSITION) CHECK((short)HIWORD(a) == p); printf("%s %s %d\n", who(w), n[LOWORD(a) % 9], p); if (LOWORD(a) == TB_ENDTRACK) knob(w); return 0; }
    case WM_NOTIFY: { NMHDR *n = (NMHDR *)b;
        if (n->code == TTN_GETDISPINFOW) { NMTTDISPINFOW *t = (NMTTDISPINFOW *)b; CHECK(t->szText[0] >= '0' && t->szText[0] <= '9'); lstrcatW(t->szText, L" %"); return 0; }
        if (n->code == UDN_DELTAPOS) { NMUPDOWN *u = (NMUPDOWN *)b; if (n->hwndFrom == hexmore && u->iPos + u->iDelta > 0x12) { printf("hex says no at %d\n", u->iPos); return 1; } return 0; }
        if (n->code == RBN_CHEVRONPUSHED) { NMREBARCHEVRON *c = (NMREBARCHEVRON *)b; printf("what's missing in %d, data %d\n", c->wID, (int)c->lParam); return 0; }
        if (n->code == RBN_LAYOUTCHANGED) { printf("other order\n"); bands(); return 0; }
        if (n->code == RBN_BEGINDRAG) { printf("takes %d\n", ((NMREBAR *)b)->wID); return 0; }
        // the last slider's line is the program's own
        if (n->hwndFrom == part && n->code == NM_CUSTOMDRAW) { NMCUSTOMDRAW *c = (NMCUSTOMDRAW *)b; if (c->dwDrawStage == CDDS_PREPAINT) return CDRF_NOTIFYITEMDRAW; if (c->dwDrawStage == CDDS_ITEMPREPAINT && c->dwItemSpec == TBCD_CHANNEL) { HBRUSH g = CreateSolidBrush(RGB(40, 160, 90)); FillRect(c->hdc, &c->rc, g); DeleteObject(g); return CDRF_SKIPDEFAULT; } return CDRF_DODEFAULT; }
        return 0; }
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, m, a, b);
}
static HWND make(const WCHAR *cls, DWORD s, int x, int y, int w, int h, HWND p) { static int id = 100; HWND k = CreateWindowExW(0, cls, 0, WS_CHILD | WS_VISIBLE | s, x, y, w, h, p, (HMENU)(INT_PTR)id++, GetModuleHandleW(0), 0); CHECK(k); return k; }

static void sliders(void) {
    volume = make(TRACKBAR_CLASSW, WS_TABSTOP | TBS_AUTOTICKS | TBS_TOOLTIPS, 20, 130, 300, 44, top); CHECK(S(volume, TBM_GETRANGEMAX, 0, 0) == 100 && S(volume, TBM_GETPAGESIZE, 0, 0) == 20 && S(volume, TBM_GETLINESIZE, 0, 0) == 1);
    S(volume, TBM_SETTICFREQ, 10, 0); CHECK(S(volume, TBM_GETNUMTICS, 0, 0) == 11 && S(volume, TBM_GETTIC, 0, 0) == 10 && S(volume, TBM_GETTIC, 9, 0) == -1); S(volume, TBM_SETPOS, TRUE, 40); CHECK(S(volume, TBM_GETPOS, 0, 0) == 40); CHECK(S(volume, TBM_GETTOOLTIPS, 0, 0));
    S(volume, TBM_SETPOS, TRUE, 4000); CHECK(S(volume, TBM_GETPOS, 0, 0) == 100); S(volume, TBM_SETPOS, TRUE, 40);
    balance = make(TRACKBAR_CLASSW, WS_TABSTOP | TBS_NOTICKS, 20, 190, 300, 30, top); S(balance, TBM_SETRANGE, TRUE, MAKELPARAM(-50, 50)); CHECK(S(balance, TBM_GETRANGEMIN, 0, 0) == -50 && S(balance, TBM_GETPOS, 0, 0) == 0 && S(balance, TBM_GETNUMTICS, 0, 0) == 0);
    RECT r, q; S(balance, TBM_GETTHUMBRECT, 0, &r); S(balance, TBM_GETCHANNELRECT, 0, &q); CHECK(abs((r.left + r.right) / 2 - (q.left + q.right) / 2) <= 1 && r.top < q.top && r.bottom > q.bottom);
    part = make(TRACKBAR_CLASSW, WS_TABSTOP | TBS_BOTH | TBS_ENABLESELRANGE, 20, 240, 300, 44, top); S(part, TBM_SETRANGEMIN, FALSE, 10); S(part, TBM_SETRANGEMAX, FALSE, 90); S(part, TBM_SETSEL, TRUE, MAKELPARAM(30, 60)); CHECK(S(part, TBM_GETSELSTART, 0, 0) == 30 && S(part, TBM_GETSELEND, 0, 0) == 60 && S(part, TBM_GETPOS, 0, 0) == 10);
    CHECK(S(part, TBM_SETTIC, 0, 50) && !S(part, TBM_SETTIC, 0, 500) && S(part, TBM_GETNUMTICS, 0, 0) == 3 && S(part, TBM_GETTIC, 0, 0) == 50); CHECK(S(part, TBM_GETTICPOS, 0, 0) > 100); CHECK(S(part, TBM_SETPAGESIZE, 0, 7) == 16 && S(part, TBM_SETLINESIZE, 0, 3) == 1);
    up = make(TRACKBAR_CLASSW, WS_TABSTOP | TBS_VERT | TBS_AUTOTICKS, 360, 130, 44, 160, top); S(up, TBM_SETRANGE, TRUE, MAKELPARAM(0, 10)); S(up, TBM_SETPOS, TRUE, 3); off = make(TRACKBAR_CLASSW, WS_DISABLED | TBS_VERT | TBS_NOTICKS, 420, 130, 30, 160, top); S(off, TBM_SETPOS, TRUE, 50);
    HWND a = make(L"Static", 0, 0, 0, 30, 20, top), z = make(L"Static", 0, 0, 0, 36, 20, top); SetWindowTextW(a, L"Left"); SetWindowTextW(z, L"Right"); HWND w = make(TRACKBAR_CLASSW, TBS_NOTICKS, 510, 190, 140, 30, top); S(w, TBM_SETBUDDY, TRUE, a); S(w, TBM_SETBUDDY, FALSE, z); CHECK((HWND)S(w, TBM_GETBUDDY, TRUE, 0) == a); RECT b; GetWindowRect(a, &r); GetWindowRect(w, &q); GetWindowRect(z, &b); CHECK(r.right == q.left && b.left == q.right);
}
static void arrows(void) {
    WCHAR t[40]; field = make(L"Edit", WS_BORDER | WS_TABSTOP, 20, 310, 120, 26, top); more = make(UPDOWN_CLASSW, UDS_ALIGNRIGHT | UDS_SETBUDDYINT | UDS_ARROWKEYS | UDS_AUTOBUDDY, 0, 0, 0, 0, top); CHECK((HWND)S(more, UDM_GETBUDDY, 0, 0) == field);
    RECT r, q; GetWindowRect(field, &r); GetWindowRect(more, &q); CHECK(r.right <= q.left && q.right - r.left == 120 && q.bottom - q.top == r.bottom - r.top);
    int lo, hi; S(more, UDM_GETRANGE32, &lo, &hi); CHECK(lo == 100 && hi == 0); S(more, UDM_SETRANGE32, 0, 5000); CHECK(S(more, UDM_SETPOS32, 0, 1234) == 0); GetWindowTextW(field, t, 40); CHECK(!lstrcmpW(t, L"1,234")); CHECK(S(more, UDM_GETPOS32, 0, 0) == 1234);
    SetWindowTextW(field, L"77"); BOOL bad = TRUE; CHECK(S(more, UDM_GETPOS32, 0, &bad) == 77 && !bad); SetWindowTextW(field, L"what"); CHECK(HIWORD(S(more, UDM_GETPOS, 0, 0)) == 1); S(more, UDM_SETPOS32, 0, 998);
    UDACCEL ac[4]; CHECK(S(more, UDM_GETACCEL, 4, ac) == 3 && ac[0].nInc == 1 && ac[2].nInc == 20);
    hex = make(L"Edit", WS_BORDER | WS_TABSTOP, 160, 310, 120, 26, top); hexmore = CreateUpDownControl(WS_CHILD | WS_VISIBLE | UDS_ALIGNLEFT | UDS_SETBUDDYINT, 0, 0, 0, 0, top, 50, GetModuleHandleW(0), hex, 255, 0, 16); CHECK(hexmore); CHECK(S(hexmore, UDM_SETBASE, 16, 0) == 10); GetWindowTextW(hex, t, 40); CHECK(!lstrcmpW(t, L"0x0010")); CHECK(S(hexmore, UDM_GETRANGE, 0, 0) == 255);
    turn = make(UPDOWN_CLASSW, UDS_HORZ | UDS_WRAP, 300, 310, 50, 26, top); S(turn, UDM_SETRANGE, 0, MAKELPARAM(3, 0)); CHECK(S(turn, UDM_GETPOS, 0, 0) == 0);
}
static void band(int id, DWORD style, HWND w, const WCHAR *t, int cx, int least, int ideal) { REBARBANDINFOW b = { sizeof b, RBBIM_STYLE | RBBIM_CHILD | RBBIM_CHILDSIZE | RBBIM_SIZE | RBBIM_ID | RBBIM_IDEALSIZE | RBBIM_LPARAM }; if (t) { b.fMask |= RBBIM_TEXT; b.lpText = (WCHAR *)t; } b.fStyle = style; b.hwndChild = w; b.cxMinChild = least; b.cyMinChild = 26; b.cx = cx; b.wID = id; b.cxIdeal = ideal; b.lParam = id * 7; CHECK(S(strip, RB_INSERTBANDW, -1, &b)); }
static void strips(void) {
    strip = CreateWindowExW(WS_EX_TOOLWINDOW, REBARCLASSNAMEW, 0, WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | RBS_VARHEIGHT | RBS_BANDBORDERS | CCS_NODIVIDER, 0, 0, 0, 0, top, 0, GetModuleHandleW(0), 0); CHECK(strip); REBARINFO i = { sizeof i }; CHECK(S(strip, RB_SETBARINFO, 0, &i));
    bar = make(TOOLBARCLASSNAMEW, TBSTYLE_FLAT | CCS_NORESIZE | CCS_NODIVIDER | CCS_NOPARENTALIGN, 0, 0, 0, 0, strip); S(bar, TB_BUTTONSTRUCTSIZE, sizeof(TBBUTTON), 0); TBADDBITMAP s = { HINST_COMMCTRL, IDB_STD_SMALL_COLOR }; S(bar, TB_ADDBITMAP, 0, &s); static const int n[] = { STD_FILENEW, STD_FILEOPEN, STD_FILESAVE, STD_CUT, STD_COPY, STD_PASTE, STD_UNDO, STD_REDOW }; TBBUTTON b[8] = {0}; for (int k = 0; k < 8; k++) { b[k].iBitmap = n[k]; b[k].idCommand = 10 + k; b[k].fsState = TBSTATE_ENABLED; } CHECK(S(bar, TB_ADDBUTTONSW, 8, b)); SIZE z; S(bar, TB_GETMAXSIZE, 0, &z);
    address = make(L"Edit", WS_BORDER, 0, 0, 0, 26, top); SetWindowTextW(address, L"C:\\Sketches"); look = make(L"Edit", WS_BORDER, 0, 0, 0, 26, top); band(1, RBBS_USECHEVRON, bar, 0, z.cx + 30, 60, z.cx); band(2, 0, address, L"Address", 200, 80, 0); band(3, RBBS_BREAK, look, L"Find", 300, 60, 0);
    CHECK(GetParent(address) == strip && S(strip, RB_GETBANDCOUNT, 0, 0) == 3 && S(strip, RB_GETROWCOUNT, 0, 0) == 2 && S(strip, RB_IDTOINDEX, 2, 0) == 1 && S(strip, RB_IDTOINDEX, 9, 0) == -1); RECT r, q, c; GetClientRect(top, &c); S(strip, RB_GETRECT, 0, &r); S(strip, RB_GETRECT, 1, &q); CHECK(r.left == 0 && r.right == q.left && q.right == c.right && r.top == q.top); GetClientRect(strip, &q); CHECK(q.bottom == (int)S(strip, RB_GETBARHEIGHT, 0, 0) && q.right == c.right);
    WCHAR t[20]; REBARBANDINFOW g = { sizeof g, RBBIM_TEXT | RBBIM_ID | RBBIM_CHILD | RBBIM_LPARAM }; g.lpText = t; g.cch = 20; CHECK(S(strip, RB_GETBANDINFOW, 1, &g) && !lstrcmpW(t, L"Address") && g.wID == 2 && g.hwndChild == address && g.lParam == 14); char ta[20]; g.lpText = (WCHAR *)ta; CHECK(S(strip, RB_GETBANDINFOA, 2, &g) && !strcmp(ta, "Find"));
    RBHITTESTINFO h = { { 6, r.top + 10 } }; CHECK(S(strip, RB_HITTEST, 0, &h) == 0 && h.flags == RBHT_GRABBER && h.iBand == 0); int was = S(strip, RB_GETBARHEIGHT, 0, 0); S(strip, RB_SHOWBAND, 2, FALSE); CHECK(S(strip, RB_GETROWCOUNT, 0, 0) == 1 && (int)S(strip, RB_GETBARHEIGHT, 0, 0) < was && !IsWindowVisible(look)); S(strip, RB_SHOWBAND, 2, TRUE); CHECK((int)S(strip, RB_GETBARHEIGHT, 0, 0) == was && GetWindowLongW(look, GWL_STYLE) & WS_VISIBLE);
    band(4, 0, 0, L"gone", 50, 0, 0); CHECK(S(strip, RB_GETBANDCOUNT, 0, 0) == 4 && S(strip, RB_DELETEBAND, 3, 0) && S(strip, RB_GETBANDCOUNT, 0, 0) == 3);
}
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); HINSTANCE inst = GetModuleHandleW(0); INITCOMMONCONTROLSEX ic = { sizeof ic, ICC_BAR_CLASSES | ICC_COOL_CLASSES | ICC_UPDOWN_CLASS }; InitCommonControlsEx(&ic); WNDCLASSW c = { 0, proc, 0, 0, inst, 0, LoadCursorW(0, (LPCWSTR)IDC_ARROW), (HBRUSH)(COLOR_BTNFACE + 1), 0, L"mixer" }; RegisterClassW(&c);
    top = CreateWindowW(L"mixer", L"Mixer", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 40, 40, 720, 420, 0, 0, inst, 0); strips(); sliders(); arrows();
    ShowWindow(top, SW_SHOW); SetFocus(volume); knob(volume); knob(balance); knob(part); knob(up); bands(); RECT r; GetClientRect(more, &r); place("arrows more", more, r); GetClientRect(hexmore, &r); place("arrows hex", hexmore, r); GetClientRect(turn, &r); place("arrows turn", turn, r); printf("%s\n", wrong ? "checked, NOT RIGHT" : "checked, all right");
    MSG m; while (GetMessageW(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); return wrong ? 1 : 77;
}
