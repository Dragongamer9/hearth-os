// Keys and the mouse through DirectInput, the way games ask: what's held now, and everything that happened in order. use.py presses them.
#define COBJMACROS
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <dinput.h>
#include <stdio.h>
static int over; static HANDLE ring; static IDirectInputDevice8W *keys, *mouse;
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) { if (m == WM_DESTROY) { over = 1; PostQuitMessage(0); } return DefWindowProcW(h, m, w, l); }
#define OK(x) do { HRESULT r_ = (x); if (r_ != 0) { printf("WRONG line %d: %s gave %#lx\n", __LINE__, #x, (long)r_); return 1; } } while (0)
static BOOL CALLBACK one(const DIDEVICEINSTANCEW *i, void *n) { printf("device %x\n", (unsigned)(i->dwDevType & 0xff)); ++*(int *)n; return DIENUM_CONTINUE; }
int WINAPI WinMain(HINSTANCE i, HINSTANCE p, LPSTR line, int show) {
    setvbuf(stdout, 0, _IONBF, 0); WNDCLASSW c = { 0, proc, 0, 0, i, 0, LoadCursorW(0, (LPCWSTR)IDC_ARROW), GetStockObject(WHITE_BRUSH), 0, L"keys" }; RegisterClassW(&c);
    HWND h = CreateWindowW(L"keys", L"Keys and mouse", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 500, 400, 0, 0, i, 0); IDirectInput8W *d; DIPROPDWORD room = { { sizeof room, sizeof room.diph, 0, DIPH_DEVICE }, 64 }; int n = 0;
    OK(DirectInput8Create(i, DIRECTINPUT_VERSION, &IID_IDirectInput8W, (void **)&d, 0)); OK(IDirectInput8_EnumDevices(d, DI8DEVCLASS_KEYBOARD, one, &n, DIEDFL_ATTACHEDONLY)); OK(IDirectInput8_EnumDevices(d, DI8DEVCLASS_POINTER, one, &n, DIEDFL_ATTACHEDONLY));
    if (n != 2) printf("WRONG: %d devices\n", n);
    OK(IDirectInput8_CreateDevice(d, &GUID_SysKeyboard, &keys, 0)); OK(IDirectInputDevice8_SetDataFormat(keys, &c_dfDIKeyboard)); OK(IDirectInputDevice8_SetCooperativeLevel(keys, h, DISCL_FOREGROUND | DISCL_NONEXCLUSIVE));
    OK(IDirectInput8_CreateDevice(d, &GUID_SysMouse, &mouse, 0)); OK(IDirectInputDevice8_SetDataFormat(mouse, &c_dfDIMouse2)); OK(IDirectInputDevice8_SetCooperativeLevel(mouse, h, DISCL_FOREGROUND | DISCL_NONEXCLUSIVE));
    OK(IDirectInputDevice8_SetProperty(keys, DIPROP_BUFFERSIZE, &room.diph)); OK(IDirectInputDevice8_SetProperty(mouse, DIPROP_BUFFERSIZE, &room.diph)); ring = CreateEventW(0, FALSE, FALSE, 0); OK(IDirectInputDevice8_SetEventNotification(keys, ring));
    BYTE was[256] = { 0 }; LONG x = 0, y = 0, z = 0; DWORD seq = 0; int rang = 0, old[3] = { 0 }; DIMOUSESTATE2 m; MSG msg;
    while (!over) {
        while (PeekMessageW(&msg, 0, 0, 0, PM_REMOVE)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
        HRESULT a = IDirectInputDevice8_Acquire(keys); IDirectInputDevice8_Acquire(mouse); if (a == DI_OK) printf("ready\n");
        // (looked at seldom on purpose: a quick press has to be heard all the same)
        Sleep(60); if (WaitForSingleObject(ring, 0) == WAIT_OBJECT_0 && !rang++) printf("rang\n");
        DIDEVICEOBJECTDATA e[64]; DWORD k = 64; OK(IDirectInputDevice8_GetDeviceData(keys, sizeof e[0], e, &k, 0));
        for (DWORD j = 0; j < k; j++) { printf("key %02lx %s\n", e[j].dwOfs, e[j].dwData & 0x80 ? "down" : "up"); if (seq && (LONG)(e[j].dwSequence - seq) <= 0) printf("WRONG: out of order\n"); seq = e[j].dwSequence; }
        k = 64; OK(IDirectInputDevice8_GetDeviceData(mouse, sizeof e[0], e, &k, 0)); for (DWORD j = 0; j < k; j++) if (e[j].dwOfs >= DIMOFS_BUTTON0) printf("button %lu %s\n", e[j].dwOfs - DIMOFS_BUTTON0, e[j].dwData & 0x80 ? "down" : "up");
        BYTE s[256]; OK(IDirectInputDevice8_GetDeviceState(keys, sizeof s, s)); for (int j = 0; j < 256; j++) if (s[j] != was[j]) { printf("held %02x %s\n", j, s[j] ? "yes" : "no"); was[j] = s[j]; }
        OK(IDirectInputDevice8_GetDeviceState(mouse, sizeof m, &m)); x += m.lX; y += m.lY; z += m.lZ; if (x != old[0] || y != old[1] || z != old[2]) { printf("moved %ld %ld %ld\n", x, y, z); old[0] = x; old[1] = y; old[2] = z; }
    }
    OK(IDirectInputDevice8_Unacquire(keys)); OK(IDirectInputDevice8_Unacquire(mouse)); printf("released %lu %lu\n", IDirectInputDevice8_Release(keys), IDirectInputDevice8_Release(mouse)); IDirectInput8_Release(d); printf("ALL RIGHT\n"); return 77;
}
