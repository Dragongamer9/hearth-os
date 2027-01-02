// A controller through XInput: pad.py plays the one holding it, and shakes back what it feels.
#include <windows.h>
#include <xinput.h>
#include <stdio.h>
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s (%04x %d %d %d %d %d %d)\n", __LINE__, #x, s.Gamepad.wButtons, s.Gamepad.bLeftTrigger, s.Gamepad.bRightTrigger, s.Gamepad.sThumbLX, s.Gamepad.sThumbLY, s.Gamepad.sThumbRX, s.Gamepad.sThumbRY); } } while (0)
static XINPUT_STATE s;
static int until(WORD b, DWORD ms) { DWORD t = GetTickCount(); while (GetTickCount() - t < ms) { if (XInputGetState(0, &s) == 0 && s.Gamepad.wButtons == b) return 1; Sleep(5); } return 0; }
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); XINPUT_CAPABILITIES c; XINPUT_BATTERY_INFORMATION b; XINPUT_KEYSTROKE k; XINPUT_VIBRATION v = { 0x8000, 0x4000 };
    CHECK(XInputGetState(4, &s) == ERROR_BAD_ARGUMENTS); CHECK(XInputGetState(0, &s) == ERROR_DEVICE_NOT_CONNECTED); printf("ready\n");
    CHECK(until(0, 15000)); DWORD n = s.dwPacketNumber; CHECK(XInputGetState(0, &s) == 0 && s.dwPacketNumber == n); CHECK(XInputGetState(1, &s) == ERROR_DEVICE_NOT_CONNECTED);
    CHECK(XInputGetCapabilities(0, 0, &c) == 0 && c.Type == XINPUT_DEVTYPE_GAMEPAD && c.Flags & XINPUT_CAPS_FFB_SUPPORTED); CHECK(XInputGetBatteryInformation(0, 0, &b) == 0 && b.BatteryType == BATTERY_TYPE_WIRED);
    printf("one\n"); CHECK(until(XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_UP, 5000)); CHECK(s.dwPacketNumber != n);
    printf("two\n"); CHECK(until(XINPUT_GAMEPAD_Y | XINPUT_GAMEPAD_LEFT_SHOULDER, 5000)); CHECK(s.Gamepad.sThumbLX == 32767 && s.Gamepad.sThumbLY == 32767 && s.Gamepad.sThumbRX == -32768 && s.Gamepad.bLeftTrigger == 255 && s.Gamepad.bRightTrigger == 128);
    CHECK(XInputGetKeystroke(0, 0, &k) == 0 && k.Flags == XINPUT_KEYSTROKE_KEYDOWN);
    CHECK(XInputSetState(0, &v) == 0); printf("shake\n"); CHECK(until(XINPUT_GAMEPAD_START, 5000)); v.wLeftMotorSpeed = v.wRightMotorSpeed = 0; CHECK(XInputSetState(0, &v) == 0); printf("still\n"); CHECK(until(XINPUT_GAMEPAD_BACK, 5000));
    printf("leave\n"); DWORD t = GetTickCount(); while (XInputGetState(0, &s) == 0 && GetTickCount() - t < 5000) Sleep(5); CHECK(XInputGetState(0, &s) == ERROR_DEVICE_NOT_CONNECTED);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 0;
}
