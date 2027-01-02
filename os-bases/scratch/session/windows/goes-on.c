// Keeps something, and then asks for a function our own layer doesn't have: Brackhorn goes on with Proton by itself, and there it has to find what it kept.
// What happened is written beside it. (tests.d/37-windows-programs.sh)
#include <windows.h>
#include <stdio.h>
int WINAPI WinMain(HINSTANCE i, HINSTANCE p, LPSTR line, int show) {
    char at[400], kept[40] = "nothing"; DWORD zoom = 0, n = sizeof zoom; HKEY k;
    GetEnvironmentVariableA("APPDATA", at, 300); strcat(at, "\\Northfield"); CreateDirectoryA(at, 0); strcat(at, "\\kept.txt");
    FILE *f = fopen(at, "r"); if (f) { fgets(kept, sizeof kept, f); fclose(f); }
    RegCreateKeyExA(HKEY_CURRENT_USER, "Software\\Northfield", 0, 0, 0, KEY_ALL_ACCESS, 0, &k, 0); RegQueryValueExA(k, "Zoom", 0, 0, (BYTE *)&zoom, &n);
    f = fopen("goes-on.txt", "a"); fprintf(f, "found %s %lu, %s\n", kept, zoom, GetProcAddress(GetModuleHandleA("ntdll.dll"), "wine_get_version") ? "with Proton" : "with ours"); fclose(f);
    f = fopen(at, "w"); fputs("this", f); fclose(f); zoom++; RegSetValueExA(k, "Zoom", 0, REG_DWORD, (BYTE *)&zoom, sizeof zoom); RegCloseKey(k);
    PaintDesktop(0);
    f = fopen("goes-on.txt", "a"); fprintf(f, "went on\n"); fclose(f);
    MessageBoxA(0, "It went on by itself.", "Goes on", MB_OK); return 0;
}
