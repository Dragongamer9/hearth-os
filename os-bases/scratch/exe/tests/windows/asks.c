// The windows that ask (a color, a font, a printer, the paper, the task dialog) and the fields for dates, keys and addresses. Each is opened by its name;
// use.py answers, and what came out is said here.
#define UNICODE
#define _UNICODE
#define _WIN32_WINNT 0x0600
#include <windows.h>
#include <commctrl.h>
#include <commdlg.h>
#include <winspool.h>
#include <stdio.h>
static int wrong; static HWND top; static HINSTANCE inst;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
#define S(h, m, a, b) SendMessageW(h, m, (WPARAM)(a), (LPARAM)(b))

static UINT_PTR CALLBACK hook(HWND h, UINT m, WPARAM a, LPARAM b) { static int begun; if (m == WM_INITDIALOG && !begun++) printf("hook begins with %lu\n", *(DWORD *)b == sizeof(CHOOSECOLORW) ? 1ul : 0ul); return 0; }
static void color(void) {
    COLORREF own[16]; for (int i = 0; i < 16; i++) own[i] = RGB(i * 16, 255 - i * 16, 128);
    CHOOSECOLORW c = { sizeof c, top, 0, RGB(0xf7, 0x63, 0x0c), own, CC_RGBINIT | CC_FULLOPEN | CC_ENABLEHOOK, 7, hook }; BOOL ok = ChooseColorW(&c);
    printf("color %d %02x%02x%02x own %06lx\n", ok, GetRValue(c.rgbResult), GetGValue(c.rgbResult), GetBValue(c.rgbResult), own[0]); CHECK(ok || CommDlgExtendedError() == 0);
    CHOOSECOLORW d = { 5 }; CHECK(!ChooseColorW(&d) && CommDlgExtendedError() == CDERR_STRUCTSIZE);
}
static void font(void) {
    LOGFONTW f = { -16, 0, 0, 0, FW_BOLD }; lstrcpyW(f.lfFaceName, L"Liberation Serif"); CHOOSEFONTW c = { sizeof c, top, 0, &f, 0, CF_SCREENFONTS | CF_EFFECTS | CF_INITTOLOGFONTSTRUCT, RGB(0, 0x80, 0) };
    BOOL ok = ChooseFontW(&c); printf("font %d %ls %ld weight %ld italic %d under %d size %d type %x color %06lx\n", ok, f.lfFaceName, f.lfHeight, f.lfWeight, f.lfItalic, f.lfUnderline, c.iPointSize, c.nFontType, c.rgbColors);
    LOGFONTA g = { 0 }; CHOOSEFONTA a = { sizeof a, top, 0, &g, 0, CF_SCREENFONTS | CF_LIMITSIZE }; a.nSizeMin = 20; a.nSizeMax = 10; CHECK(!ChooseFontA(&a) && CommDlgExtendedError() == CFERR_MAXLESSTHANMIN);
}
static void print(void) {
    PRINTER_INFO_4W *p; DWORD need = 0, n = 0; CHECK(!EnumPrintersW(PRINTER_ENUM_LOCAL, 0, 4, 0, 0, &need, &n) && GetLastError() == ERROR_INSUFFICIENT_BUFFER); p = malloc(need); CHECK(EnumPrintersW(PRINTER_ENUM_LOCAL, 0, 4, (BYTE *)p, need, &need, &n)); for (DWORD i = 0; i < n; i++) printf("printer %ls\n", p[i].pPrinterName);
    char def[80]; DWORD k = 80; CHECK(GetDefaultPrinterA(def, &k)); printf("usual %s\n", def); HANDLE h; CHECK(OpenPrinterA(def, &h, 0)); LONG z = DocumentPropertiesA(0, h, def, 0, 0, 0); CHECK(z >= (LONG)sizeof(DEVMODEA)); DEVMODEA *m = malloc(z); CHECK(DocumentPropertiesA(0, h, def, m, 0, DM_OUT_BUFFER) == IDOK && m->dmPaperSize == DMPAPER_LETTER && !strcmp((char *)m->dmDeviceName, def)); ClosePrinter(h);
    WORD sizes[20]; CHECK(DeviceCapabilitiesA(def, 0, DC_PAPERS, (char *)sizes, 0) > 4 && sizes[0] == DMPAPER_LETTER); CHECK(!CreateDCA(0, "no such printer", 0, 0));
    PRINTDLGW d = { sizeof d, top }; d.Flags = PD_RETURNDC | PD_NOSELECTION; d.nFromPage = 1; d.nToPage = 3; d.nMinPage = 1; d.nMaxPage = 9; d.nCopies = 1; BOOL ok = PrintDlgW(&d);
    if (!ok) { printf("print 0 %lx\n", CommDlgExtendedError()); return; }
    DEVNAMES *v = GlobalLock(d.hDevNames); DEVMODEW *w = GlobalLock(d.hDevMode); printf("print 1 on %ls, %s, paper %d, pages %s %d to %d, copies %d\n", (WCHAR *)v + v->wDeviceOffset, w->dmOrientation == DMORIENT_LANDSCAPE ? "sideways" : "upright", w->dmPaperSize, d.Flags & PD_PAGENUMS ? "from" : "all", d.nFromPage, d.nToPage, d.nCopies);
    HDC c = d.hDC; int dx = GetDeviceCaps(c, LOGPIXELSX), wide = GetDeviceCaps(c, HORZRES); CHECK(dx == 300 && GetDeviceCaps(c, TECHNOLOGY) == DT_RASPRINTER && GetDeviceCaps(c, PHYSICALWIDTH) >= wide); DOCINFOW i = { sizeof i, L"Two pages" }; int r = StartDocW(c, &i); printf("begun %s\n", r > 0 ? "yes" : "no");
    HFONT f = CreateFontW(-dx, 0, 0, 0, FW_BOLD, 0, 0, 0, 0, 0, 0, 0, 0, L"Arial"); SelectObject(c, f); for (int n = 1; n <= 2; n++) { CHECK(StartPage(c) > 0); WCHAR t[20]; wsprintfW(t, L"Page %d", n); TextOutW(c, dx, dx, t, lstrlenW(t)); HBRUSH b = CreateSolidBrush(n == 1 ? RGB(247, 99, 12) : RGB(0, 0, 0)); RECT q = { dx, dx * 3, dx * 2, dx * 4 }; FillRect(c, &q, b); DeleteObject(b); CHECK(EndPage(c) > 0); }
    printf("ended %d\n", EndDoc(c) > 0); CHECK(StartPage(c) <= 0); DeleteDC(c); DeleteObject(f);
}
static void page(void) {
    PAGESETUPDLGW d = { sizeof d, top }; d.Flags = PSD_INTHOUSANDTHSOFINCHES | PSD_MARGINS | PSD_MINMARGINS; SetRect(&d.rtMargin, 1000, 1000, 1250, 500); SetRect(&d.rtMinMargin, 250, 250, 250, 250); BOOL ok = PageSetupDlgW(&d);
    printf("page %d %ld x %ld edges %ld %ld %ld %ld\n", ok, d.ptPaperSize.x, d.ptPaperSize.y, d.rtMargin.left, d.rtMargin.top, d.rtMargin.right, d.rtMargin.bottom); PAGESETUPDLGW e = { sizeof e, top }; e.Flags = PSD_RETURNDEFAULT; CHECK(PageSetupDlgW(&e) && e.hDevMode && e.hDevNames && e.ptPaperSize.x == 8500);
}

static int times; static TASKDIALOGCONFIG second;
static HRESULT CALLBACK heard(HWND h, UINT m, WPARAM a, LPARAM b, LONG_PTR data) {
    CHECK(data == 42);
    switch (m) {
    case TDN_CREATED: printf("created\n"); S(h, TDM_SET_PROGRESS_BAR_RANGE, 0, MAKELPARAM(0, 50)); S(h, TDM_ENABLE_BUTTON, 102, FALSE); break;
    case TDN_TIMER: if (++times == 3) { S(h, TDM_SET_PROGRESS_BAR_POS, 30, 0); S(h, TDM_SET_ELEMENT_TEXT, TDE_CONTENT, L"Three sheets are done. <a href=\"more\">Read more</a> about sheets."); S(h, TDM_ENABLE_BUTTON, 102, TRUE); printf("three times\n"); return S_FALSE; } break;
    case TDN_HYPERLINK_CLICKED: printf("link %ls\n", (WCHAR *)b); break;
    case TDN_RADIO_BUTTON_CLICKED: printf("choice %d\n", (int)a); break;
    case TDN_VERIFICATION_CLICKED: printf("check %d\n", (int)a); break;
    case TDN_EXPANDO_BUTTON_CLICKED: printf("open %d\n", (int)a); break;
    case TDN_BUTTON_CLICKED: printf("button %d\n", (int)a); if (a == 101) { S(h, TDM_NAVIGATE_PAGE, 0, &second); return S_FALSE; } break;
    case TDN_NAVIGATED: printf("second page\n"); break;
    case TDN_DESTROYED: printf("destroyed\n"); break;
    }
    return S_OK;
}
static void task(void) {
    HRESULT (WINAPI *go)(const TASKDIALOGCONFIG *, int *, int *, BOOL *) = (void *)GetProcAddress(GetModuleHandleW(L"comctl32"), (char *)345); CHECK(go); if (!go) return;
    TASKDIALOG_BUTTON b[] = { { 101, L"Print the rest\nSheets 4 to 9 are still missing. It takes about two minutes." }, { 102, L"Keep what's there" } }, r[] = { { 201, L"On this printer" }, { 202, L"On another one" } };
    TASKDIALOGCONFIG c = { sizeof c, top, inst }; c.dwFlags = TDF_ENABLE_HYPERLINKS | TDF_USE_COMMAND_LINKS | TDF_SHOW_PROGRESS_BAR | TDF_CALLBACK_TIMER | TDF_ALLOW_DIALOG_CANCELLATION; c.dwCommonButtons = TDCBF_CANCEL_BUTTON; c.pszWindowTitle = L"River house"; c.pszMainIcon = TD_WARNING_ICON; c.pszMainInstruction = L"The paper ran out before all sheets were printed"; c.pszContent = L"Put in more paper, and go on where it stopped. <a href=\"help\">How it's done</a>";
    c.cButtons = 2; c.pButtons = b; c.cRadioButtons = 2; c.pRadioButtons = r; c.pszVerificationText = L"Do this every time"; c.pszExpandedInformation = L"Tray 2 is empty. The printer said so at 4:12 PM, after sheet 3."; c.pszFooterIcon = TD_INFORMATION_ICON; c.pszFooter = L"Paper is in the cabinet below."; c.pfCallback = heard; c.lpCallbackData = 42;
    second = (TASKDIALOGCONFIG){ sizeof second, top, inst }; second.dwFlags = TDF_SHOW_MARQUEE_PROGRESS_BAR; second.dwCommonButtons = TDCBF_YES_BUTTON | TDCBF_NO_BUTTON; second.nDefaultButton = IDNO; second.pszWindowTitle = L"River house"; second.pszMainInstruction = L"Printing the rest"; second.pszContent = L"Shall it stop here?"; second.pszMainIcon = TD_SHIELD_ICON; second.pfCallback = heard; second.lpCallbackData = 42;
    int n = 0, k = 0; BOOL v = 0; HRESULT h = go(&c, &n, &k, &v); printf("task %lx button %d choice %d check %d\n", h, n, k, v); c.cbSize = 7; CHECK(go(&c, 0, 0, 0) == E_INVALIDARG);
}
static void plain_task(void) { HRESULT (WINAPI *go)(HWND, HINSTANCE, PCWSTR, PCWSTR, PCWSTR, int, PCWSTR, int *) = (void *)GetProcAddress(GetModuleHandleW(L"comctl32"), "TaskDialog"); CHECK(go); int n = 0; if (go) printf("plain %lx", go(top, inst, L"Sketcher", L"Keep this drawing?", L"It was changed a minute ago.", TDCBF_YES_BUTTON | TDCBF_NO_BUTTON | TDCBF_CANCEL_BUTTON, TD_INFORMATION_ICON, &n)); printf(" button %d\n", n); }

// ---- the fields
static HWND day, long_day, hour, maybe, own, month, keys, net, text;
static void said(const char *n, const SYSTEMTIME *t) { printf("%s %d-%02d-%02d %02d:%02d:%02d\n", n, t->wYear, t->wMonth, t->wDay, t->wHour, t->wMinute, t->wSecond); }
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_COMMAND: if ((HWND)b == net && HIWORD(a) == EN_CHANGE) { DWORD v = 0; int n = S(net, IPM_GETADDRESS, 0, &v); printf("net %d %lx\n", n, v); } if ((HWND)b == keys && HIWORD(a) == EN_CHANGE) printf("keys %x\n", (unsigned)S(keys, HKM_GETHOTKEY, 0, 0)); return 0;
    case WM_NOTIFY: { NMHDR *n = (NMHDR *)b; const char *w = n->hwndFrom == day ? "day" : n->hwndFrom == long_day ? "long" : n->hwndFrom == hour ? "hour" : n->hwndFrom == maybe ? "maybe" : n->hwndFrom == own ? "own" : "?";
        if (n->code == DTN_DATETIMECHANGE) { NMDATETIMECHANGE *c = (NMDATETIMECHANGE *)b; if (c->dwFlags == GDT_NONE) printf("%s none\n", w); else said(w, &c->st); }
        if (n->code == DTN_DROPDOWN) { HWND q = (HWND)S(n->hwndFrom, DTM_GETMONTHCAL, 0, 0); CHECK(IsWindow(q)); printf("%s drops\n", w); } if (n->code == DTN_CLOSEUP) printf("%s shuts\n", w);
        if (n->code == DTN_FORMATQUERYW) { NMDATETIMEFORMATQUERYW *f = (void *)b; CHECK(!lstrcmpW(f->pszFormat, L"XX")); f->szMax.cx = 60; f->szMax.cy = 16; }
        if (n->code == DTN_FORMATW) { NMDATETIMEFORMATW *f = (void *)b; CHECK(!lstrcmpW(f->pszFormat, L"XX")); wsprintfW(f->szDisplay, L"Q%d", (f->st.wMonth - 1) / 3 + 1); }
        if (n->code == DTN_WMKEYDOWNW) { NMDATETIMEWMKEYDOWNW *k = (void *)b; if (k->nVirtKey == VK_UP && k->st.wMonth < 10) k->st.wMonth += 3; }
        if (n->code == MCN_SELCHANGE || n->code == MCN_SELECT) { NMSELCHANGE *s = (void *)b; printf("%s %d/%d to %d/%d\n", n->code == MCN_SELECT ? "picked" : "moved", s->stSelStart.wMonth, s->stSelStart.wDay, s->stSelEnd.wMonth, s->stSelEnd.wDay); }
        if (n->code == MCN_GETDAYSTATE) { NMDAYSTATE *s = (void *)b; for (int i = 0; i < s->cDayState; i++) s->prgDayState[i] = 1 << 9 | 1 << 19; }
        if (n->code == IPN_FIELDCHANGED) printf("part %d is %d\n", ((NMIPADDRESS *)b)->iField, ((NMIPADDRESS *)b)->iValue);
        if (n->hwndFrom == text && (n->code == NM_CLICK || n->code == NM_RETURN)) { NMLINK *l = (NMLINK *)b; printf("link %d %ls %ls\n", l->item.iLink, l->item.szID, l->item.szUrl); }
        return 0; }
    case WM_DESTROY: if (h == top) PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, m, a, b);
}
static HWND make(const WCHAR *cls, DWORD s, int x, int y, int w, int h) { static int id = 100; HWND k = CreateWindowExW(0, cls, 0, WS_CHILD | WS_VISIBLE | WS_TABSTOP | s, x, y, w, h, top, (HMENU)(INT_PTR)id++, inst, 0); CHECK(k); return k; }
static void fields(void) {
    SYSTEMTIME t = { 2027, 1, 0, 31, 15, 7, 9, 0 }, q, two[2]; day = make(DATETIMEPICK_CLASSW, 0, 20, 20, 150, 28); CHECK(S(day, DTM_SETSYSTEMTIME, GDT_VALID, &t)); CHECK(S(day, DTM_GETSYSTEMTIME, 0, &q) == GDT_VALID && q.wYear == 2027 && q.wDay == 31 && q.wDayOfWeek == 0 && q.wHour == 15); WCHAR s[80]; GetWindowTextW(day, s, 80); CHECK(!lstrcmpW(s, L"1/31/2027"));
    t.wDay = 32; CHECK(!S(day, DTM_SETSYSTEMTIME, GDT_VALID, &t)); t.wDay = 31; CHECK(!S(day, DTM_SETSYSTEMTIME, GDT_NONE, 0)); GetSystemTime(&two[0]); two[0].wYear = 2020; two[0].wMonth = 1; two[0].wDay = 5; two[1] = two[0]; two[1].wYear = 2030; CHECK(S(day, DTM_SETRANGE, GDTR_MIN | GDTR_MAX, two)); memset(two, 0, sizeof two); CHECK(S(day, DTM_GETRANGE, 0, two) == (GDTR_MIN | GDTR_MAX) && two[0].wYear == 2020 && two[1].wYear == 2030);
    long_day = make(DATETIMEPICK_CLASSW, DTS_LONGDATEFORMAT, 190, 20, 250, 28); S(long_day, DTM_SETSYSTEMTIME, GDT_VALID, &t); GetWindowTextW(long_day, s, 80); CHECK(!lstrcmpW(s, L"Sunday, January 31, 2027")); hour = make(DATETIMEPICK_CLASSW, DTS_TIMEFORMAT, 20, 60, 150, 28); S(hour, DTM_SETSYSTEMTIME, GDT_VALID, &t); GetWindowTextW(hour, s, 80); CHECK(!lstrcmpW(s, L"3:07:09 PM"));
    maybe = make(DATETIMEPICK_CLASSW, DTS_SHOWNONE, 190, 60, 250, 28); CHECK(S(maybe, DTM_SETSYSTEMTIME, GDT_NONE, 0)); CHECK(S(maybe, DTM_GETSYSTEMTIME, 0, &q) == GDT_NONE); own = make(DATETIMEPICK_CLASSW, DTS_RIGHTALIGN, 20, 100, 150, 28); S(own, DTM_SETFORMATW, 0, L"XX' of 'yyyy"); S(own, DTM_SETSYSTEMTIME, GDT_VALID, &t); GetWindowTextW(own, s, 80); CHECK(!lstrcmpW(s, L"Q1 of 2027"));
    DATETIMEPICKERINFO i = { sizeof i }; CHECK(S(day, DTM_GETDATETIMEPICKERINFO, 0, &i)); CHECK(i.rcButton.right == 150 && i.rcButton.left > 100 && !i.hwndUD && !i.hwndDropDown && i.stateCheck == STATE_SYSTEM_INVISIBLE);
    month = make(MONTHCAL_CLASSW, MCS_MULTISELECT | MCS_DAYSTATE | MCS_WEEKNUMBERS, 460, 20, 300, 300); RECT r; CHECK(S(month, MCM_GETMINREQRECT, 0, &r)); SetWindowPos(month, 0, 0, 0, r.right, r.bottom, SWP_NOMOVE | SWP_NOZORDER); two[0] = two[1] = t; two[0].wDay = 12; two[1].wDay = 15; CHECK(S(month, MCM_SETMAXSELCOUNT, 10, 0) && S(month, MCM_SETSELRANGE, 0, two)); memset(two, 0, sizeof two); CHECK(S(month, MCM_GETSELRANGE, 0, two) && two[0].wDay == 12 && two[1].wDay == 15);
    two[0].wDay = 1; two[1].wDay = 20; CHECK(!S(month, MCM_SETSELRANGE, 0, two)); CHECK(S(month, MCM_GETCALENDARCOUNT, 0, 0) == 1); CHECK(S(month, MCM_GETMONTHRANGE, GMR_DAYSTATE, two) == 3 && two[0].wMonth == 12 && two[0].wDay == 27 && two[1].wMonth == 2); t.wDay = 2; S(month, MCM_SETTODAY, 0, &t);
    // where a day is, for use.py: the 20th
    for (int y = 0; y < r.bottom; y += 3) for (int x = 0; x < r.right; x += 3) { MCHITTESTINFO h = { sizeof h, { x, y } }; if (S(month, MCM_HITTEST, 0, &h) == MCHT_CALENDARDATE && h.st.wDay == 20) { printf("the 20th at %d %d\n", 460 + x + 4, 20 + y + 4); goto found; } } CHECK(!"the 20th"); found:;
    keys = make(HOTKEY_CLASSW, 0, 20, 150, 150, 28); S(keys, HKM_SETRULES, HKCOMB_NONE | HKCOMB_S, HOTKEYF_CONTROL | HOTKEYF_ALT); S(keys, HKM_SETHOTKEY, MAKEWORD('K', HOTKEYF_CONTROL | HOTKEYF_ALT), 0); CHECK(S(keys, HKM_GETHOTKEY, 0, 0) == MAKEWORD('K', HOTKEYF_CONTROL | HOTKEYF_ALT));
    net = make(WC_IPADDRESSW, 0, 190, 150, 160, 28); CHECK(S(net, IPM_ISBLANK, 0, 0)); S(net, IPM_SETADDRESS, 0, MAKEIPADDRESS(192, 168, 0, 1)); DWORD v; CHECK(S(net, IPM_GETADDRESS, 0, &v) == 4 && v == 0xc0a80001); CHECK(S(net, IPM_SETRANGE, 3, MAKEIPRANGE(1, 99))); GetWindowTextW(net, s, 80); CHECK(!lstrcmpW(s, L"192.168.0.1"));
    text = make(L"SysLink", 0, 20, 200, 420, 44); SetWindowTextW(text, L"These fields are described in <a id=\"book\">the book</a> and on <a href=\"https://brackhorn.example/fields\">a page</a>, which also says what each of their parts does."); LITEM l = { LIF_ITEMINDEX | LIF_URL, 1 }; CHECK(S(text, LM_GETITEM, 0, &l) && !lstrcmpW(l.szUrl, L"https://brackhorn.example/fields"));
    CHECK(S(text, LM_GETIDEALHEIGHT, 420, 0) > 20); HWND off = make(DATETIMEPICK_CLASSW, WS_DISABLED, 20, 260, 150, 28); (void)off; EnableWindow(make(WC_IPADDRESSW, 0, 190, 260, 160, 28), FALSE); HWND b = make(L"Button", BS_COMMANDLINK, 20, 310, 420, 64); SetWindowTextW(b, L"Put them in order"); S(b, BCM_SETNOTE, 0, L"The ones that were filled in last come first."); CHECK(S(b, BCM_GETNOTELENGTH, 0, 0) == 44);
    ShowWindow(top, SW_SHOW); SetFocus(day); printf("checked\n"); MSG m; while (GetMessageW(&m, 0, 0, 0) > 0) if (!IsDialogMessageW(top, &m)) { TranslateMessage(&m); DispatchMessageW(&m); }
}
int main(int n, char **v) {
    setvbuf(stdout, 0, _IONBF, 0); inst = GetModuleHandleW(0); INITCOMMONCONTROLSEX ic = { sizeof ic, ICC_DATE_CLASSES | ICC_HOTKEY_CLASS | ICC_INTERNET_CLASSES | ICC_LINK_CLASS | ICC_STANDARD_CLASSES }; InitCommonControlsEx(&ic); WNDCLASSW c = { 0, proc, 0, 0, inst, 0, LoadCursorW(0, (LPCWSTR)IDC_ARROW), (HBRUSH)(COLOR_BTNFACE + 1), 0, L"asks" }; RegisterClassW(&c);
    const char *k = n > 1 ? v[1] : ""; int big = !strcmp(k, "fields"); top = CreateWindowW(L"asks", L"Asks", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 40, 40, big ? 780 : 700, big ? 430 : 500, 0, 0, inst, 0); if (!big) ShowWindow(top, SW_SHOW);
    if (big) fields(); else if (!strcmp(k, "color")) color(); else if (!strcmp(k, "font")) font(); else if (!strcmp(k, "print")) print(); else if (!strcmp(k, "page")) page(); else if (!strcmp(k, "task")) task(); else if (!strcmp(k, "plain")) plain_task();
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); return wrong ? 1 : 77;
}
