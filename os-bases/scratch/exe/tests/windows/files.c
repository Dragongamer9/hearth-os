// What programs ask the shell to do with files, and the box for formatted text. It answers for itself: "ALL RIGHT" when everything is as it should be.
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <richedit.h>
#include <stdio.h>
#include <stdlib.h>
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
static WCHAR base[MAX_PATH];
static WCHAR *in(const WCHAR *n) { static WCHAR all[8][MAX_PATH]; static int i; WCHAR *t = all[i++ & 7]; wsprintfW(t, L"%s\\%s", base, n); t[lstrlenW(t) + 1] = 0; return t; }
static void put(const WCHAR *n, const char *t) { DWORD k; HANDLE f = CreateFileW(in(n), GENERIC_WRITE, 0, 0, CREATE_ALWAYS, 0, 0); WriteFile(f, t, strlen(t), &k, 0); CloseHandle(f); }
static int is(const WCHAR *n, const char *t) { char b[100] = ""; DWORD k = 0; HANDLE f = CreateFileW(in(n), GENERIC_READ, 1, 0, OPEN_EXISTING, 0, 0); if (f == INVALID_HANDLE_VALUE) return 0; ReadFile(f, b, 99, &k, 0); CloseHandle(f); return !strcmp(b, t); }
static int there(const WCHAR *n) { return GetFileAttributesW(in(n)) != INVALID_FILE_ATTRIBUTES; }
static int doit(UINT what, const WCHAR *from, const WCHAR *to, int flags) { SHFILEOPSTRUCTW o = { 0, what, from, to, flags | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI, TRUE }; int r = SHFileOperationW(&o); CHECK(!o.fAnyOperationsAborted); return r; }
static DWORD CALLBACK give(DWORD_PTR with, LPBYTE to, LONG n, LONG *got) { const char **p = (void *)with; int k = strlen(*p); if (k > 7) k = 7; if (k > n) k = n; memcpy(to, *p, k); *p += k; *got = k; return 0; }
static DWORD CALLBACK take(DWORD_PTR with, LPBYTE from, LONG n, LONG *got) { strncat((char *)with, (char *)from, n); *got = n; return 0; }
static int changes, picks, other; static CHARRANGE picked;
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) { if (m == WM_APP + 3 && a == 7 && b == 8) other |= 1; if (m == WM_APP + 4 && a == 9 && b == 10) other |= 2; if (m == WM_COMMAND && HIWORD(a) == EN_CHANGE) changes++; if (m == WM_NOTIFY && ((NMHDR *)b)->code == EN_SELCHANGE) { SELCHANGE *s = (void *)b; picks++; picked = s->chrg; CHECK(s->nmhdr.idFrom == 9); } return DefWindowProcW(h, m, a, b); }

int main(int n, char **v) {
    if (n > 2) { // the other half of a program: it leaves messages for a window of the first
        HWND h = (HWND)(UINT_PTR)strtoul(v[1], 0, 10); DWORD who = 0;
        return GetWindowThreadProcessId(h, &who) && who == strtoul(v[2], 0, 10) && who != GetCurrentProcessId() && IsWindow(h) && !IsWindow((HWND)((UINT_PTR)h + 0x8000)) && PostMessageW(h, WM_APP + 3, 7, 8) && SendNotifyMessageW(h, WM_APP + 4, 9, 10) && !PostMessageW((HWND)((UINT_PTR)h + 0x8000), WM_APP, 0, 0) ? 42 : 43;
    }
    if (n > 1) return 41;
    GetTempPathW(MAX_PATH, base); lstrcatW(base, L"files-test"); base[lstrlenW(base) + 1] = 0;
    doit(FO_DELETE, base, 0, 0);
    CHECK(CreateDirectoryW(base, 0)); put(L"a.txt", "one"); put(L"b.txt", "two"); CreateDirectoryW(in(L"deep"), 0); put(L"deep\\c.txt", "three");
    // copied, moved, renamed
    CHECK(!doit(FO_COPY, in(L"a.txt"), in(L"copy.txt"), 0) && is(L"copy.txt", "one") && is(L"a.txt", "one"));
    CHECK(!doit(FO_COPY, in(L"*.txt"), in(L"new\\"), 0) && is(L"new\\a.txt", "one") && is(L"new\\b.txt", "two") && is(L"new\\copy.txt", "one") && !there(L"new\\deep"));
    CHECK(!doit(FO_COPY, in(L"deep"), in(L"new"), 0) && is(L"new\\deep\\c.txt", "three"));
    CHECK(!doit(FO_COPY, in(L"a.txt"), in(L"new"), FOF_RENAMEONCOLLISION) && is(L"new\\a - Copy.txt", "one"));
    CHECK(!doit(FO_MOVE, in(L"copy.txt"), in(L"deep"), 0) && is(L"deep\\copy.txt", "one") && !there(L"copy.txt"));
    CHECK(!doit(FO_RENAME, in(L"b.txt"), in(L"d.txt"), 0) && is(L"d.txt", "two") && !there(L"b.txt"));
    CHECK(doit(FO_COPY, in(L"nothing.txt"), in(L"x.txt"), 0) && !there(L"x.txt"));
    WCHAR two[600]; int k = wsprintfW(two, L"%s\\a.txt", base) + 1; k += wsprintfW(two + k, L"%s\\d.txt", base) + 1; two[k] = 0;
    CHECK(!doit(FO_COPY, two, in(L"both"), 0) && is(L"both\\a.txt", "one") && is(L"both\\d.txt", "two"));
    // into the Trash (the test looks there), and for good
    put(L"to the trash \u00e9.txt", "thrown away");
    CHECK(!doit(FO_DELETE, in(L"to the trash \u00e9.txt"), 0, FOF_ALLOWUNDO) && !there(L"to the trash \u00e9.txt"));
    CHECK(!doit(FO_DELETE, in(L"new"), 0, 0) && !there(L"new"));
    CHECK(CopyFileExW(in(L"a.txt"), in(L"e.txt"), 0, 0, 0, 0) && is(L"e.txt", "one") && !CopyFileExW(in(L"a.txt"), in(L"e.txt"), 0, 0, 0, COPY_FILE_FAIL_IF_EXISTS) && GetLastError() == ERROR_FILE_EXISTS);
    // a folder that's watched
    HANDLE c = FindFirstChangeNotificationW(base, FALSE, FILE_NOTIFY_CHANGE_FILE_NAME);
    CHECK(c != INVALID_HANDLE_VALUE && WaitForSingleObject(c, 50) == WAIT_TIMEOUT); put(L"fresh.txt", "x");
    CHECK(WaitForSingleObject(c, 2000) == WAIT_OBJECT_0 && FindNextChangeNotification(c) && WaitForSingleObject(c, 50) == WAIT_TIMEOUT && FindCloseChangeNotification(c));
    // what files are
    SHFILEINFOW i; memset(&i, 0xee, sizeof i); HICON big[2] = { 0, 0 }, small[2] = { 0, 0 }; WCHAR me[MAX_PATH]; GetModuleFileNameW(0, me, MAX_PATH);
    CHECK(SHGetFileInfoW(in(L"a.txt"), 0, &i, sizeof i, SHGFI_ICON | SHGFI_DISPLAYNAME | SHGFI_TYPENAME | SHGFI_ATTRIBUTES | SHGFI_SYSICONINDEX));
    CHECK(!wcscmp(i.szDisplayName, L"a.txt") && !wcscmp(i.szTypeName, L"Text Document") && (i.dwAttributes & SFGAO_FILESYSTEM) && !(i.dwAttributes & SFGAO_FOLDER)); ICONINFO ii; CHECK(GetIconInfo(i.hIcon, &ii) && DestroyIcon(i.hIcon)); int first = i.iIcon;
    HIMAGELIST all = (void *)SHGetFileInfoW(L"folder", FILE_ATTRIBUTE_DIRECTORY, &i, sizeof i, SHGFI_USEFILEATTRIBUTES | SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_TYPENAME); CHECK(all && i.iIcon != first && !wcscmp(i.szTypeName, L"File folder"));
    CHECK(!SHGetFileInfoW(in(L"nothing.txt"), 0, &i, sizeof i, SHGFI_ICON)); SHFILEINFOA ia; CHECK(SHGetFileInfoA("x.zip", FILE_ATTRIBUTE_NORMAL, &ia, sizeof ia, SHGFI_USEFILEATTRIBUTES | SHGFI_TYPENAME) && !strcmp(ia.szTypeName, "ZIP File"));
    WCHAR other[MAX_PATH]; lstrcpyW(other, me); lstrcpyW(wcsrchr(other, '\\') + 1, L"sketcher.exe");
    CHECK(ExtractIconExW(other, -1, 0, 0, 0) >= 1 && ExtractIconExW(other, 0, big, small, 1) == 1 && big[0] && small[0] && !big[1] && !small[1] && DestroyIcon(big[0]) && DestroyIcon(small[0]));
    // a program that's started and waited for
    SHELLEXECUTEINFOW x = { sizeof x, SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI, 0, L"open", me, L"once more", 0, SW_SHOW }; DWORD code = 0;
    CHECK(ShellExecuteExW(&x) && x.hProcess && (INT_PTR)x.hInstApp > 32 && WaitForSingleObject(x.hProcess, 10000) == WAIT_OBJECT_0 && GetExitCodeProcess(x.hProcess, &code) && code == 41 && CloseHandle(x.hProcess));
    x.lpFile = L"C:\\nothing here.exe"; CHECK(!ShellExecuteExW(&x) && GetLastError() == ERROR_FILE_NOT_FOUND && (INT_PTR)x.hInstApp == SE_ERR_FNF);
    // formatted text
    CHECK(LoadLibraryW(L"riched20.dll") && LoadLibraryW(L"Msftedit.dll"));
    WNDCLASSW cl = { 0, proc, 0, 0, GetModuleHandleW(0), 0, 0, 0, 0, L"files" }; RegisterClassW(&cl);
    HWND top = CreateWindowW(L"files", L"Files", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 500, 300, 0, 0, 0, 0), e = CreateWindowExW(WS_EX_CLIENTEDGE, L"RichEdit20W", L"", WS_CHILD | WS_VISIBLE | ES_MULTILINE | WS_VSCROLL, 10, 10, 460, 200, top, (HMENU)9, 0, 0); CHECK(top && e);
    const char *r = "{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}\\b A licence\\b0\\par second {\\i line}\\par}"; EDITSTREAM s = { (DWORD_PTR)&r, 1, give }; WCHAR w[200] = L""; char out[400] = "";
    SendMessageW(e, EM_STREAMIN, SF_RTF, (LPARAM)&s); CHECK(!s.dwError); GetWindowTextW(e, w, 200); CHECK(!wcsncmp(w, L"A licence\r\nsecond line", 22)); CHECK(!changes);
    EDITSTREAM o = { (DWORD_PTR)out, 1, take }; SendMessageW(e, EM_STREAMOUT, SF_TEXT, (LPARAM)&o); CHECK(!o.dwError && !strncmp(out, "A licence\r\nsecond line", 22));
    SendMessageW(e, EM_SETEVENTMASK, 0, ENM_CHANGE | ENM_SELCHANGE); CHARRANGE g = { 2, 9 }, got = { 0, 0 }; SendMessageW(e, EM_EXSETSEL, 0, (LPARAM)&g); SendMessageW(e, EM_EXGETSEL, 0, (LPARAM)&got); CHECK(got.cpMin == 2 && got.cpMax == 9 && picks == 1 && picked.cpMin == 2 && picked.cpMax == 9);
    CHECK(SendMessageW(e, EM_GETSELTEXT, 0, (LPARAM)w) == 7 && !wcscmp(w, L"licence")); SendMessageW(e, EM_REPLACESEL, 0, (LPARAM)L"word"); CHECK(changes == 1);
    TEXTRANGEW t = { { 0, 6 }, w }; CHECK(SendMessageW(e, EM_GETTEXTRANGE, 0, (LPARAM)&t) == 6 && !wcscmp(w, L"A word")); FINDTEXTEXW f = { { 0, -1 }, L"SECOND" }; CHECK(SendMessageW(e, EM_FINDTEXTEXW, FR_DOWN, (LPARAM)&f) == 8 && f.chrgText.cpMin == 8 && f.chrgText.cpMax == 14 && SendMessageW(e, EM_FINDTEXTEXW, FR_DOWN | FR_MATCHCASE, (LPARAM)&f) == -1);
    SendMessageW(e, EM_SETBKGNDCOLOR, 0, RGB(40, 60, 90)); CHARFORMATW cf = { sizeof cf, CFM_SIZE | CFM_BOLD, CFE_BOLD, 320 }; CHECK(SendMessageW(e, EM_SETCHARFORMAT, SCF_ALL, (LPARAM)&cf)); UpdateWindow(e);
    // a window of this program, from another one
    WCHAR args[60]; wsprintfW(args, L"%u %u", (UINT)(UINT_PTR)top, GetCurrentProcessId()); x.lpFile = me; x.lpParameters = args; CHECK(ShellExecuteExW(&x) && WaitForSingleObject(x.hProcess, 10000) == WAIT_OBJECT_0 && GetExitCodeProcess(x.hProcess, &code) && code == 42 && CloseHandle(x.hProcess));
    MSG m; DWORD until = GetTickCount() + 1500; puts("look"); fflush(stdout); while (GetTickCount() < until) { while (PeekMessageW(&m, 0, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageW(&m); } Sleep(10); }
    CHECK(other == 3); doit(FO_DELETE, base, 0, 0); CHECK(GetFileAttributesW(base) == INVALID_FILE_ATTRIBUTES);
    if (!wrong) puts("ALL RIGHT"); else printf("%d WRONG\n", wrong);
    return wrong != 0;
}
