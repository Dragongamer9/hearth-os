// A controller through XInput and DirectInput: pad.py plays the one holding it, and shakes back what it feels.
#define COBJMACROS
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <xinput.h>
#include <mmsystem.h>
#include <dinput.h>
#include <stdio.h>
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s (%04x %d %d %d %d %d %d)\n", __LINE__, #x, s.Gamepad.wButtons, s.Gamepad.bLeftTrigger, s.Gamepad.bRightTrigger, s.Gamepad.sThumbLX, s.Gamepad.sThumbLY, s.Gamepad.sThumbRX, s.Gamepad.sThumbRY); } } while (0)
static XINPUT_STATE s;
static int until(WORD b, DWORD ms) { DWORD t = GetTickCount(); while (GetTickCount() - t < ms) { if (XInputGetState(0, &s) == 0 && s.Gamepad.wButtons == b) return 1; Sleep(5); } return 0; }
// the same one as older games see it
static IDirectInputDevice8A *d; static DIJOYSTATE j;
#define DI(x) do { HRESULT r_ = (x); if (r_ != 0) { wrong++; printf("WRONG line %d: %s gave %#lx\n", __LINE__, #x, (long)r_); } } while (0)
static GUID which; static int many, things;
static BOOL CALLBACK found(const DIDEVICEINSTANCEA *i, void *p) { many++; which = i->guidInstance; printf("DirectInput: %s %08lx %lx\n", i->tszProductName, i->guidProduct.Data1, i->dwDevType); return DIENUM_CONTINUE; }
static BOOL CALLBACK thing(const DIDEVICEOBJECTINSTANCEA *o, void *p) { things++; if (o->dwType & DIDFT_AXIS) { DIPROPRANGE r = { { sizeof r, sizeof r.diph, o->dwType, DIPH_BYID }, -1000, 1000 }; DI(IDirectInputDevice8_SetProperty(d, DIPROP_RANGE, &r.diph)); } return DIENUM_CONTINUE; }
static void dinput(void) {
    IDirectInput8A *i; DIDEVCAPS c = { sizeof c }; DIPROPDWORD n = { { sizeof n, sizeof n.diph, 0, DIPH_DEVICE }, 32 };
    DI(DirectInput8Create(GetModuleHandleA(0), DIRECTINPUT_VERSION, &IID_IDirectInput8A, (void **)&i, 0)); DI(IDirectInput8_EnumDevices(i, DI8DEVCLASS_GAMECTRL, found, 0, DIEDFL_ATTACHEDONLY)); CHECK(many == 1);
    DI(IDirectInput8_CreateDevice(i, &which, &d, 0)); CHECK(IDirectInputDevice8_Acquire(d) == E_INVALIDARG); DI(IDirectInputDevice8_SetDataFormat(d, &c_dfDIJoystick)); DI(IDirectInputDevice8_GetCapabilities(d, &c)); CHECK(c.dwAxes == 5 && c.dwButtons == 10 && c.dwPOVs == 1);
    DI(IDirectInputDevice8_EnumObjects(d, thing, 0, DIDFT_ALL)); CHECK(things == 16); DI(IDirectInputDevice8_SetProperty(d, DIPROP_BUFFERSIZE, &n.diph)); CHECK(IDirectInputDevice8_GetDeviceState(d, sizeof j, &j) == DIERR_NOTACQUIRED); DI(IDirectInputDevice8_Acquire(d)); IDirectInput8_Release(i);
}
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); XINPUT_CAPABILITIES c; XINPUT_BATTERY_INFORMATION b; XINPUT_KEYSTROKE k; XINPUT_VIBRATION v = { 0x8000, 0x4000 };
    CHECK(XInputGetState(4, &s) == ERROR_BAD_ARGUMENTS); CHECK(XInputGetState(0, &s) == ERROR_DEVICE_NOT_CONNECTED); printf("ready\n");
    CHECK(until(0, 15000)); DWORD n = s.dwPacketNumber; CHECK(XInputGetState(0, &s) == 0 && s.dwPacketNumber == n); CHECK(XInputGetState(1, &s) == ERROR_DEVICE_NOT_CONNECTED);
    CHECK(XInputGetCapabilities(0, 0, &c) == 0 && c.Type == XINPUT_DEVTYPE_GAMEPAD && c.Flags & XINPUT_CAPS_FFB_SUPPORTED); CHECK(XInputGetBatteryInformation(0, 0, &b) == 0 && b.BatteryType == BATTERY_TYPE_WIRED);
    dinput(); printf("one\n"); CHECK(until(XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_UP, 5000)); CHECK(s.dwPacketNumber != n); DI(IDirectInputDevice8_Poll(d)); DI(IDirectInputDevice8_GetDeviceState(d, sizeof j, &j)); CHECK(j.rgbButtons[0] == 0x80 && !j.rgbButtons[1] && j.rgdwPOV[0] == 0 && j.rgdwPOV[1] == (DWORD)-1 && abs(j.lX) < 2);
    DIDEVICEOBJECTDATA e[8]; DWORD k2 = 8; DI(IDirectInputDevice8_GetDeviceData(d, sizeof *e, e, &k2, 0)); CHECK(k2 == 2 && e[0].dwOfs == DIJOFS_BUTTON0 && e[0].dwData == 0x80 && e[1].dwOfs == DIJOFS_POV(0) && e[1].dwData == 0 && e[1].dwSequence > e[0].dwSequence);
    printf("two\n"); CHECK(until(XINPUT_GAMEPAD_Y | XINPUT_GAMEPAD_LEFT_SHOULDER, 5000)); CHECK(s.Gamepad.sThumbLX == 32767 && s.Gamepad.sThumbLY == 32767 && s.Gamepad.sThumbRX == -32768 && s.Gamepad.bLeftTrigger == 255 && s.Gamepad.bRightTrigger == 128);
    DI(IDirectInputDevice8_GetDeviceState(d, sizeof j, &j)); CHECK(j.rgbButtons[3] && j.rgbButtons[4] && !j.rgbButtons[0] && j.lX == 1000 && j.lY == -1000 && j.lRx == -1000 && j.lZ > 490 && j.lZ < 505); if (wrong) printf("%ld %ld %ld %ld %ld\n", j.lX, j.lY, j.lZ, j.lRx, j.lRy);
    // and the oldest way: triggers on Z, the right stick on U and R
    JOYINFOEX x = { sizeof x, JOY_RETURNALL }; JOYCAPSA jc; CHECK(joyGetNumDevs() == 16 && joyGetPosEx(3, &x) == JOYERR_UNPLUGGED && joyGetPosEx(99, &x) == JOYERR_PARMS); CHECK(joyGetPosEx(0, &x) == JOYERR_NOERROR && x.dwXpos == 65535 && x.dwYpos == 0 && x.dwUpos == 0 && (x.dwRpos == 32767 || x.dwRpos == 32768) && x.dwZpos > 48000 && x.dwZpos < 49500 && x.dwButtons == 0x18 && x.dwPOV == JOY_POVCENTERED);
    CHECK(joyGetDevCapsA(0, &jc, sizeof jc) == JOYERR_NOERROR && jc.wNumButtons == 10 && jc.wNumAxes == 5 && jc.wCaps & JOYCAPS_HASPOV && !strcmp(jc.szPname, "Microsoft X-Box 360 pad")); if (wrong) printf("%lu %lu %lu %lu %lu %lx %lx\n", x.dwXpos, x.dwYpos, x.dwZpos, x.dwRpos, x.dwUpos, x.dwButtons, x.dwPOV);
    CHECK(XInputGetKeystroke(0, 0, &k) == 0 && k.Flags == XINPUT_KEYSTROKE_KEYDOWN);
    CHECK(XInputSetState(0, &v) == 0); printf("shake\n"); CHECK(until(XINPUT_GAMEPAD_START, 5000)); v.wLeftMotorSpeed = v.wRightMotorSpeed = 0; CHECK(XInputSetState(0, &v) == 0); printf("still\n"); CHECK(until(XINPUT_GAMEPAD_BACK, 5000));
    printf("leave\n"); DWORD t = GetTickCount(); while (XInputGetState(0, &s) == 0 && GetTickCount() - t < 5000) Sleep(5); CHECK(XInputGetState(0, &s) == ERROR_DEVICE_NOT_CONNECTED);
    CHECK(IDirectInputDevice8_GetDeviceState(d, sizeof j, &j) == DIERR_INPUTLOST); IDirectInputDevice8_Release(d);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 0;
}
