// A class of a program's own in a .dll of its own: made known in the registry, then asked for by its id. Built twice: with -DDLL the .dll, without it who asks.
#define COBJMACROS
#include <windows.h>
#include <objbase.h>
#include <stdio.h>
static const GUID CLASS = {0x8b3c9f10, 0x1c5e, 0x4d3a, {0x9a, 0x77, 0x42, 0x52, 0x41, 0x43, 0x4b, 0x01}};
#ifdef DLL
static LONG held = 0;
static HRESULT STDMETHODCALLTYPE ask(IPersist *me, REFIID id, void **out) { *out = 0; if (!IsEqualGUID(id, &IID_IUnknown) && !IsEqualGUID(id, &IID_IPersist)) return E_NOINTERFACE; *out = me; held++; return S_OK; }
static ULONG STDMETHODCALLTYPE hold(IPersist *me) { return ++held; }
static ULONG STDMETHODCALLTYPE let_go(IPersist *me) { return --held; }
static HRESULT STDMETHODCALLTYPE which(IPersist *me, CLSID *id) { *id = CLASS; return S_OK; }
static IPersistVtbl calls = {ask, hold, let_go, which}; static IPersist one = {&calls};
static HRESULT STDMETHODCALLTYPE fask(IClassFactory *me, REFIID id, void **out) { *out = 0; if (!IsEqualGUID(id, &IID_IUnknown) && !IsEqualGUID(id, &IID_IClassFactory)) return E_NOINTERFACE; *out = me; return S_OK; }
static ULONG STDMETHODCALLTYPE fhold(IClassFactory *me) { return 2; }
static HRESULT STDMETHODCALLTYPE make(IClassFactory *me, IUnknown *outer, REFIID id, void **out) { return outer ? CLASS_E_NOAGGREGATION : ask(&one, id, out); }
static HRESULT STDMETHODCALLTYPE lock(IClassFactory *me, BOOL on) { return S_OK; }
static IClassFactoryVtbl fcalls = {fask, fhold, fhold, make, lock}; static IClassFactory factory = {&fcalls};
__declspec(dllexport) HRESULT WINAPI DllGetClassObject(REFCLSID c, REFIID id, void **out) { *out = 0; return IsEqualGUID(c, &CLASS) ? fask(&factory, id, out) : CLASS_E_CLASSNOTAVAILABLE; }
#else
static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
int main(void) {
    HKEY k; WCHAR path[300], id[50], key[150]; IPersist *p = 0; CLSID c; CoInitializeEx(0, COINIT_APARTMENTTHREADED);
    CHECK(CoCreateInstance(&CLASS, 0, CLSCTX_INPROC_SERVER, &IID_IPersist, (void **)&p) == REGDB_E_CLASSNOTREG && !p);
    CHECK(StringFromGUID2(&CLASS, id, 50) == 39); swprintf(key, 150, L"Software\\Classes\\CLSID\\%ls\\InprocServer32", id); CHECK(GetFullPathNameW(L"class.dll", 300, path, 0) > 9);
    CHECK(!RegCreateKeyExW(HKEY_CURRENT_USER, key, 0, 0, 0, KEY_ALL_ACCESS, 0, &k, 0) && !RegSetValueExW(k, 0, 0, REG_SZ, (BYTE *)path, (lstrlenW(path) + 1) * 2)); RegCloseKey(k);
    CHECK(CoCreateInstance(&CLASS, 0, CLSCTX_INPROC_SERVER, &IID_IPersist, (void **)&p) == S_OK && p); if (p) { CHECK(IPersist_GetClassID(p, &c) == S_OK && IsEqualGUID(&c, &CLASS)); CHECK(IPersist_Release(p) == 0); }
    key[lstrlenW(key) - 15] = 0; CHECK(!RegDeleteTreeW(HKEY_CURRENT_USER, key)); CHECK(CoCreateInstance(&CLASS, 0, CLSCTX_INPROC_SERVER, &IID_IPersist, (void **)&p) == REGDB_E_CLASSNOTREG);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 75;
}
#endif
