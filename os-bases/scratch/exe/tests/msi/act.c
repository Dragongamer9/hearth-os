// The .dll of a test installer: steps of its own, as makers write them. What it finds wrong it says, and then the installer fails.
#include <windows.h>
#include <msi.h>
#include <msiquery.h>
#include <stdio.h>
#define CHECK(x) do { if (!(x)) { printf("WRONG line %d: %s\n", __LINE__, #x); fflush(stdout); return ERROR_INSTALL_FAILURE; } } while (0)
static void put(const WCHAR *f, const WCHAR *t) { char b[600]; DWORD k, n = WideCharToMultiByte(CP_UTF8, 0, t, -1, b, 600, 0, 0) - 1; HANDLE h = CreateFileW(f, GENERIC_WRITE, 0, 0, CREATE_ALWAYS, 0, 0); WriteFile(h, b, n, &k, 0); CloseHandle(h); }
// While the steps are gone through: it may look at everything.
__declspec(dllexport) UINT __stdcall Look(MSIHANDLE m) {
    WCHAR t[600]; DWORD n = 600; INSTALLSTATE was, to; MSIHANDLE d, v, r, q;
    CHECK(!MsiGetPropertyW(m, L"ProductName", t, &n) && !wcscmp(t, L"North Sketcher") && n == 14); n = 3; CHECK(MsiGetPropertyW(m, L"ProductName", t, &n) == ERROR_MORE_DATA && n == 14 && !wcscmp(t, L"No"));
    n = 600; CHECK(!MsiGetPropertyW(m, L"NoSuchThing", t, &n) && !n && !*t); char a[60]; n = 60; CHECK(!MsiGetPropertyA(m, "NOTE", a, &n) && !strncmp(a, "North Sketcher in C:\\", 21));
    n = 600; CHECK(!MsiGetTargetPathW(m, L"INSTALLDIR", t, &n) && n > 10 && t[n - 1] == '\\');
    CHECK(!MsiGetFeatureStateW(m, L"Main", &was, &to) && was == INSTALLSTATE_ABSENT && to == INSTALLSTATE_LOCAL && !MsiGetComponentStateW(m, L"App", &was, &to) && to == INSTALLSTATE_LOCAL && MsiGetFeatureStateW(m, L"None", &was, &to) == ERROR_UNKNOWN_FEATURE);
    CHECK(!MsiGetMode(m, MSIRUNMODE_SCHEDULED) && MsiEvaluateConditionW(m, L"NOT Installed AND &Main = 3") == MSICONDITION_TRUE && MsiEvaluateConditionW(m, L"a b") == MSICONDITION_ERROR);
    // its tables, asked as SQL
    CHECK((d = MsiGetActiveDatabase(m)) && MsiDatabaseIsTablePersistentW(d, L"File") == MSICONDITION_TRUE && MsiDatabaseIsTablePersistentW(d, L"Nothing") == MSICONDITION_NONE);
    CHECK(!MsiDatabaseOpenViewW(d, L"SELECT `File`.`File`, `File`.`FileSize`, `Component`.`Directory_` FROM `File`, `Component` WHERE `File`.`Component_` = `Component`.`Component` AND `File`.`File` = ?", &v) && (q = MsiCreateRecord(1)) && !MsiRecordSetStringW(q, 1, L"small.exe") && !MsiViewExecute(v, q));
    CHECK(!MsiViewFetch(v, &r) && MsiRecordGetFieldCount(r) == 3 && MsiRecordGetInteger(r, 2) > 1000); n = 600; CHECK(!MsiRecordGetStringW(r, 3, t, &n) && !wcscmp(t, L"INSTALLDIR")); MsiCloseHandle(r); CHECK(MsiViewFetch(v, &r) == ERROR_NO_MORE_ITEMS); MsiCloseHandle(v);
    CHECK(MsiDatabaseOpenViewW(d, L"SELECT nonsense", &v) == ERROR_BAD_QUERY_SYNTAX);
    // a small file of its own
    CHECK(!MsiDatabaseOpenViewW(d, L"SELECT `Data` FROM `Binary` WHERE `Name` = 'words'", &v) && !MsiViewExecute(v, 0) && !MsiViewFetch(v, &r) && MsiRecordDataSize(r, 1) == 11); n = 60; memset(a, 0, 60); CHECK(!MsiRecordReadStream(r, 1, a, &n) && n == 11 && !strcmp(a, "small words")); MsiCloseHandle(r); MsiCloseHandle(v);
    // a row more, for as long as it's installed: it's written to the registry like the others
    CHECK(!MsiDatabaseOpenViewW(d, L"INSERT INTO `Registry` (`Registry`, `Root`, `Key`, `Name`, `Value`, `Component_`) VALUES ('more', 2, 'Software\\North\\Sketcher', 'More', 'from a step', 'App') TEMPORARY", &v) && !MsiViewExecute(v, 0)); MsiCloseHandle(v);
    // a text made of a record
    r = MsiCreateRecord(2); MsiRecordSetStringW(r, 0, L"[1] and [2] in [ProductName]"); MsiRecordSetStringW(r, 1, L"one"); MsiRecordSetInteger(r, 2, 2); n = 600; CHECK(!MsiFormatRecordW(m, r, t, &n) && !wcscmp(t, L"one and 2 in North Sketcher")); MsiProcessMessage(m, INSTALLMESSAGE_INFO, r); MsiCloseHandle(r);
    // and what's to be done later: first how it's undone, then the thing itself
    n = 600; WCHAR x[700]; MsiGetPropertyW(m, L"INSTALLDIR", t, &n); wsprintfW(x, L"%slater.txt", t); CHECK(!MsiSetPropertyW(m, L"Back", x) && !MsiDoActionW(m, L"Back") && !MsiSetPropertyW(m, L"Later", x) && !MsiDoActionW(m, L"Later"));
    CHECK(MsiQueryProductStateW(L"{00000000-0000-0000-0000-000000000000}") == INSTALLSTATE_UNKNOWN);
    CHECK(!MsiSetPropertyW(m, L"SEEN", sizeof(void *) == 8 ? L"64 bit" : L"32 bit")); MsiCloseHandle(d); return 0;
}
// When everything is being put there: it knows three things and no more.
__declspec(dllexport) UINT __stdcall Later(MSIHANDLE m) { WCHAR t[600]; DWORD n = 600; CHECK(MsiGetMode(m, MSIRUNMODE_SCHEDULED) && !MsiGetActiveDatabase(m)); CHECK(!MsiGetPropertyW(m, L"ProductName", t, &n) && !n); n = 600; CHECK(!MsiGetPropertyW(m, L"CustomActionData", t, &n) && n > 10); put(t, L"written later"); return 0; }
__declspec(dllexport) UINT __stdcall Back(MSIHANDLE m) { WCHAR t[600]; DWORD n = 600; MsiGetPropertyW(m, L"CustomActionData", t, &n); DeleteFileW(t); put(L"C:\\ProgramData\\went back.txt", t); return 0; }
__declspec(dllexport) UINT __stdcall Fails(MSIHANDLE m) { return ERROR_INSTALL_FAILURE; }
__declspec(dllexport) UINT __stdcall Falls(MSIHANDLE m) { *(volatile int *)1 = 1; return 0; }
// (one that writes itself into the registry)
__declspec(dllexport) HRESULT __stdcall DllRegisterServer(void) { HKEY k; RegCreateKeyW(HKEY_LOCAL_MACHINE, L"Software\\North\\Itself", &k); RegSetValueExW(k, L"here", 0, REG_SZ, (void *)L"yes", 8); RegCloseKey(k); return S_OK; }
__declspec(dllexport) HRESULT __stdcall DllUnregisterServer(void) { RegDeleteKeyW(HKEY_LOCAL_MACHINE, L"Software\\North\\Itself"); return S_OK; }
