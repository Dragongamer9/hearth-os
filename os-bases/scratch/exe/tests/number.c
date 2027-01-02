// XInput asked for by number, as what was built with the old DirectX SDK does (number.sh makes the library for it). No controller is there: each says so in its own way.
#include <windows.h>
#include <xinput.h>
#include <stdio.h>
DWORD WINAPI XInputGetDSoundAudioDeviceGuids(DWORD, GUID *, GUID *);
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
int main(void) {
    XINPUT_STATE s; XINPUT_VIBRATION v = { 0, 0 }; XINPUT_CAPABILITIES c; XINPUT_BATTERY_INFORMATION b; XINPUT_KEYSTROKE k; GUID x, y; HMODULE m = GetModuleHandleA("xinput1_3.dll");
    CHECK(XInputGetState(4, &s) == ERROR_BAD_ARGUMENTS && XInputGetState(3, &s) == ERROR_DEVICE_NOT_CONNECTED); CHECK(XInputSetState(3, &v) == ERROR_DEVICE_NOT_CONNECTED); CHECK(XInputGetCapabilities(3, 0, &c) == ERROR_DEVICE_NOT_CONNECTED);
    XInputEnable(TRUE); CHECK(XInputGetDSoundAudioDeviceGuids(3, &x, &y) == ERROR_DEVICE_NOT_CONNECTED); CHECK(XInputGetBatteryInformation(3, 0, &b) == ERROR_DEVICE_NOT_CONNECTED); CHECK(XInputGetKeystroke(3, 0, &k) == ERROR_DEVICE_NOT_CONNECTED);
    static const char *names[] = { "XInputGetState", "XInputSetState", "XInputGetCapabilities", "XInputEnable", "XInputGetDSoundAudioDeviceGuids", "XInputGetBatteryInformation", "XInputGetKeystroke" };
    for (int i = 0; i < 7; i++) CHECK(GetProcAddress(m, names[i]) && GetProcAddress(m, (char *)(INT_PTR)(i + 2)) == GetProcAddress(m, names[i])); CHECK(!GetProcAddress(m, (char *)9));
    if (!wrong) printf("ALL RIGHT\n"); return wrong ? 1 : 77;
}
