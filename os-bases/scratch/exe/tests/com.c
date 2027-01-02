// COM's base: ids, texts, values, lists, classes of our own and of the program's own, and being asked for what isn't there.
#define COBJMACROS
#include <initguid.h>
#include <windows.h>
#include <ole2.h>
#include <mmdeviceapi.h>
#include <propvarutil.h>
#include <stdio.h>

static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)

DEFINE_GUID(CLSID_Mine, 0x12345678, 0x1234, 0x5678, 0x90, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67);
static LONG made = 0, left = 0;
static HRESULT WINAPI qi(IClassFactory *t, REFIID i, void **o) { if (IsEqualIID(i, &IID_IUnknown) || IsEqualIID(i, &IID_IClassFactory)) { *o = t; InterlockedIncrement(&made); return S_OK; } *o = 0; return E_NOINTERFACE; }
static ULONG WINAPI add(IClassFactory *t) { return InterlockedIncrement(&made); }
static ULONG WINAPI rel(IClassFactory *t) { InterlockedIncrement(&left); return InterlockedDecrement(&made); }
static HRESULT WINAPI create(IClassFactory *t, IUnknown *u, REFIID i, void **o) { return qi(t, i, o); }
static HRESULT WINAPI lock(IClassFactory *t, BOOL b) { return S_OK; }
static IClassFactoryVtbl table = { qi, add, rel, create, lock };
static IClassFactory mine = { &table };

int main(void) {
    setvbuf(stdout, 0, _IONBF, 0);
    WCHAR t[60], *o; GUID g, h; DWORD n;
    CHECK(CoInitializeEx(0, COINIT_APARTMENTTHREADED) == S_OK && CoInitializeEx(0, COINIT_APARTMENTTHREADED) == S_FALSE);
    CHECK(CoInitializeEx(0, COINIT_MULTITHREADED) == RPC_E_CHANGED_MODE);
    CoUninitialize();
    CHECK(StringFromGUID2(&CLSID_Mine, t, 60) == 39 && !lstrcmpW(t, L"{12345678-1234-5678-90AB-CDEF01234567}"));
    CHECK(StringFromGUID2(&CLSID_Mine, t, 20) == 0);
    CHECK(CLSIDFromString(L"{12345678-1234-5678-90ab-cdef01234567}", &g) == S_OK && IsEqualGUID(&g, &CLSID_Mine));
    CHECK(IIDFromString(L"{12345678-1234-5678-90ab}", &g) != S_OK && CLSIDFromString(L"No.Such.Thing", &g) == CO_E_CLASSSTRING);
    CHECK(CoCreateGuid(&g) == S_OK && CoCreateGuid(&h) == S_OK && !IsEqualGUID(&g, &h));
    CHECK(StringFromCLSID(&g, &o) == S_OK && CLSIDFromString(o, &h) == S_OK && IsEqualGUID(&g, &h));
    o = CoTaskMemRealloc(o, 4000); CHECK(o && o[0] == '{'); CoTaskMemFree(o);

    BSTR b = SysAllocString(L"abc"), c = SysAllocStringLen(0, 5);
    CHECK(SysStringLen(b) == 3 && SysStringByteLen(b) == 6 && b[3] == 0 && SysStringLen(c) == 5 && SysStringLen(0) == 0);
    CHECK(SysReAllocString(&b, L"longer than that") && SysStringLen(b) == 16);
    SysFreeString(c); SysFreeString(0);
    VARIANT v, w; VariantInit(&v); VariantInit(&w);
    V_VT(&v) = VT_BSTR; V_BSTR(&v) = b;
    CHECK(VariantCopy(&w, &v) == S_OK && V_BSTR(&w) != b && !lstrcmpW(V_BSTR(&w), b));
    CHECK(VariantClear(&v) == S_OK && V_VT(&v) == VT_EMPTY && VariantClear(&w) == S_OK);
    V_VT(&v) = VT_I4; V_I4(&v) = -42;
    CHECK(VariantChangeType(&w, &v, 0, VT_BSTR) == S_OK && !lstrcmpW(V_BSTR(&w), L"-42"));
    CHECK(VariantChangeType(&w, &w, 0, VT_R8) == S_OK && V_VT(&w) == VT_R8 && V_R8(&w) == -42.0);
    CHECK(VariantChangeType(&w, &v, 0, VT_UI1) == DISP_E_OVERFLOW);
    V_VT(&v) = VT_R8; V_R8(&v) = 2.5;
    CHECK(VariantChangeType(&w, &v, 0, VT_I2) == S_OK && V_I2(&w) == 2);

    SAFEARRAYBOUND d[2] = { { 3, 1 }, { 4, 0 } };
    SAFEARRAY *a = SafeArrayCreate(VT_BSTR, 2, d); LONG at[2] = { 3, 2 }, x;
    CHECK(a && SafeArrayGetDim(a) == 2 && SafeArrayGetUBound(a, 1, &x) == S_OK && x == 3 && SafeArrayGetUBound(a, 2, &x) == S_OK && x == 3);
    b = SysAllocString(L"inside"); CHECK(SafeArrayPutElement(a, at, b) == S_OK); SysFreeString(b); b = 0;
    CHECK(SafeArrayGetElement(a, at, &b) == S_OK && !lstrcmpW(b, L"inside")); SysFreeString(b);
    at[0] = 4; CHECK(SafeArrayGetElement(a, at, &b) == DISP_E_BADINDEX);
    BSTR *all; CHECK(SafeArrayAccessData(a, (void **)&all) == S_OK && !lstrcmpW(all[2 + 2 * 3], L"inside") && SafeArrayDestroy(a) == DISP_E_ARRAYISLOCKED);
    SafeArrayUnaccessData(a); CHECK(SafeArrayDestroy(a) == S_OK);

    IUnknown *u = (void *)1, *u2;
    CHECK(CoCreateInstance(&CLSID_Mine, 0, CLSCTX_ALL, &IID_IUnknown, (void **)&u) == REGDB_E_CLASSNOTREG && !u);
    CHECK(CoRegisterClassObject(&CLSID_Mine, (IUnknown *)&mine, CLSCTX_INPROC_SERVER, REGCLS_MULTIPLEUSE, &n) == S_OK);
    CHECK(CoCreateInstance(&CLSID_Mine, 0, CLSCTX_ALL, &IID_IUnknown, (void **)&u) == S_OK && u == (void *)&mine);
    IUnknown_Release(u); CHECK(CoRevokeClassObject(n) == S_OK && made == 0 && left > 0);
    // one of Windows' own: the same object from every side, and nothing it isn't
    IMMDeviceEnumerator *e = 0; IClassFactory *f;
    CHECK(CoCreateInstance(&CLSID_MMDeviceEnumerator, 0, CLSCTX_ALL, &IID_IMMDeviceEnumerator, (void **)&e) == S_OK && e);
    if (e) {
        CHECK(IMMDeviceEnumerator_QueryInterface(e, &IID_IUnknown, (void **)&u) == S_OK && IUnknown_QueryInterface(u, &IID_IUnknown, (void **)&u2) == S_OK && u == u2);
        CHECK(IUnknown_QueryInterface(u, &IID_IClassFactory, (void **)&f) == E_NOINTERFACE && !f);
        IUnknown_Release(u); IUnknown_Release(u2); CHECK(IMMDeviceEnumerator_Release(e) == 0);
    }
    CHECK(CoGetClassObject(&CLSID_MMDeviceEnumerator, CLSCTX_ALL, 0, &IID_IClassFactory, (void **)&f) == S_OK && IClassFactory_Release(f) == 0);
    PROPVARIANT p; PropVariantInit(&p); p.vt = VT_LPWSTR; p.pwszVal = CoTaskMemAlloc(20); lstrcpyW(p.pwszVal, L"x"); CHECK(PropVariantClear(&p) == S_OK && p.vt == VT_EMPTY);
    CoUninitialize();
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    return wrong ? 1 : 0;
}
