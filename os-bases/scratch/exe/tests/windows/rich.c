// The box of riched20.dll: a log in colors as games have one, and an installer's license in RTF.
#include <windows.h>
#include <richedit.h>
#include <stdio.h>
static int wrong; static HWND log_, license;
#define CHECK(c) do { if (!(c)) { printf("WRONG line %d: %s\n", __LINE__, #c); wrong++; } } while (0)
static const char text[] = "{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Arial;}{\\f1 Courier New;}}{\\colortbl ;\\red0\\green128\\blue0;}\\uc1\\f0\\fs36\\b License\\b0\\fs20\\par\\par You may \\b use\\b0  it, \\i share\\i0  it\\par\\cf1\\f1 and keep it.\\cf0\\par\\u8364?}";
static size_t gone; static DWORD CALLBACK more(DWORD_PTR who, BYTE *to, LONG n, LONG *did) { if (who != 99) return 7; LONG left = (LONG)(strlen(text) - gone); if (n > 50) n = 50; if (n > left) n = left; memcpy(to, text + gone, n); gone += n; *did = n; return 0; }
static char back[400]; static DWORD CALLBACK out(DWORD_PTR who, BYTE *from, LONG n, LONG *did) { size_t k = strlen(back); memcpy(back + k, from, n); back[k + n] = 0; *did = n; return 0; }
static void add(HWND h, const char *t, COLORREF c, int bold) {
    CHARFORMAT2A f = { 0 }; f.cbSize = sizeof f; f.dwMask = CFM_COLOR | CFM_BOLD; f.crTextColor = c; f.dwEffects = bold ? CFE_BOLD : 0; CHARRANGE end = { -1, -1 }; int n = (int)SendMessageA(h, WM_GETTEXTLENGTH, 0, 0); end.cpMin = end.cpMax = n;
    SendMessageA(h, EM_EXSETSEL, 0, (LPARAM)&end); CHECK(SendMessageA(h, EM_SETCHARFORMAT, SCF_SELECTION, (LPARAM)&f)); SendMessageA(h, EM_REPLACESEL, FALSE, (LPARAM)t);
}
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) { if (m == WM_DESTROY) PostQuitMessage(0); return DefWindowProcA(h, m, w, l); }
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); CHECK(LoadLibraryA("riched20.dll"));
    WNDCLASSA c = { 0, proc, 0, 0, GetModuleHandleA(0), 0, 0, (HBRUSH)(COLOR_BTNFACE + 1), 0, "rich" }; RegisterClassA(&c);
    HWND win = CreateWindowA("rich", "Rich text", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 60, 60, 640, 480, 0, 0, c.hInstance, 0);
    log_ = CreateWindowExA(WS_EX_CLIENTEDGE, "RichEdit20A", 0, WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE | ES_READONLY | ES_NOHIDESEL, 10, 10, 600, 200, win, (HMENU)1, c.hInstance, 0);
    license = CreateWindowExW(WS_EX_CLIENTEDGE, L"RichEdit20W", L"gone soon", WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE | ES_READONLY, 10, 220, 600, 200, win, (HMENU)2, c.hInstance, 0);
    CHECK(log_ && license);
    SendMessageA(log_, EM_SETBKGNDCOLOR, 0, RGB(70, 70, 70)); CHECK(SendMessageA(log_, EM_SETBKGNDCOLOR, 0, RGB(0, 0, 90)) == RGB(70, 70, 70));
    for (int i = 0; i < 40; i++) { char t[80]; sprintf(t, "Line %d\n", i); add(log_, t, RGB(200, 200, 200), 0); add(log_, "W_Init: all there\r\n", i % 2 ? RGB(255, 60, 60) : RGB(60, 255, 60), 1); }
    CHECK(SendMessageA(log_, EM_GETLINECOUNT, 0, 0) == 81 && SendMessageA(log_, EM_GETFIRSTVISIBLELINE, 0, 0) > 50);
    CHARRANGE r = { 7, 24 }; char a[64]; SendMessageA(log_, EM_EXSETSEL, 0, (LPARAM)&r); CHECK(SendMessageA(log_, EM_GETSELTEXT, 0, (LPARAM)a) == 17 && !strcmp(a, "W_Init: all there"));
    CHARFORMATA f = { sizeof f }; DWORD m = SendMessageA(log_, EM_GETCHARFORMAT, SCF_SELECTION, (LPARAM)&f); CHECK(m == f.dwMask && m & CFM_COLOR && m & CFM_BOLD && f.crTextColor == RGB(60, 255, 60) && f.dwEffects & CFE_BOLD && f.yHeight > 100);
    r.cpMin = 0; SendMessageA(log_, EM_EXSETSEL, 0, (LPARAM)&r); f.cbSize = sizeof f; CHECK(!(SendMessageA(log_, EM_GETCHARFORMAT, SCF_SELECTION, (LPARAM)&f) & CFM_COLOR)); SendMessageA(log_, EM_EXGETSEL, 0, (LPARAM)&r); CHECK(r.cpMin == 0 && r.cpMax == 24);
    GETTEXTLENGTHEX one = { GTL_DEFAULT, 1252 }, two = { GTL_USECRLF, 1252 }; LRESULT n1 = SendMessageA(log_, EM_GETTEXTLENGTHEX, (WPARAM)&one, 0); CHECK(SendMessageA(log_, EM_GETTEXTLENGTHEX, (WPARAM)&two, 0) == n1 + 80 && GetWindowTextLengthA(log_) == n1 + 80);
    FINDTEXTEXA q = { { 30, -1 }, "line 1", { 0, 0 } }; CHECK(SendMessageA(log_, EM_FINDTEXTEX, FR_DOWN, (LPARAM)&q) == q.chrgText.cpMin && q.chrgText.cpMax - q.chrgText.cpMin == 6); CHECK(SendMessageA(log_, EM_FINDTEXTEX, FR_DOWN | FR_MATCHCASE, (LPARAM)&q) == -1);
    r.cpMin = r.cpMax = (LONG)n1; SendMessageA(log_, EM_EXSETSEL, 0, (LPARAM)&r); SendMessageA(log_, EM_SCROLLCARET, 0, 0);

    EDITSTREAM s = { 99, 0, more }; LRESULT got = SendMessageW(license, EM_STREAMIN, SF_RTF, (LPARAM)&s); CHECK(got == 48 && !s.dwError);
    WCHAR w[200], p[20]; CHECK(GetWindowTextW(license, w, 200) == 52 && !wcscmp(w, L"License\r\n\r\nYou may use it, share it\r\nand keep it.\r\n\x20ac"));
    TEXTRANGEW t = { { 9, 16 }, p }; CHECK(SendMessageW(license, EM_GETTEXTRANGE, 0, (LPARAM)&t) == 7 && !wcscmp(p, L"You may"));
    CHARFORMATW g = { sizeof g }; r.cpMin = 17; r.cpMax = 20; SendMessageW(license, EM_EXSETSEL, 0, (LPARAM)&r); SendMessageW(license, EM_GETCHARFORMAT, SCF_SELECTION, (LPARAM)&g); CHECK(g.dwEffects & CFE_BOLD && g.dwEffects & CFE_AUTOCOLOR && g.yHeight == 200 && !wcscmp(g.szFaceName, L"Arial"));
    s.dwCookie = 1; SendMessageW(license, EM_STREAMOUT, SF_TEXT | SFF_SELECTION, (LPARAM)&s); s.pfnCallback = out; SendMessageW(license, EM_STREAMOUT, SF_TEXT | SFF_SELECTION, (LPARAM)&s); CHECK(!strcmp(back, "use"));
    r.cpMin = r.cpMax = 0; SendMessageW(license, EM_EXSETSEL, 0, (LPARAM)&r);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    MSG x; while (GetMessageA(&x, 0, 0, 0) > 0) { TranslateMessage(&x); DispatchMessageA(&x); } return wrong ? 1 : 79;
}
