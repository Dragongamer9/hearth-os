// Locks for reading and writing and condition variables, with many threads that want the same all the time; and memory and texts, every length and place.
// The same program is built for 64 and for 32 bit.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static volatile LONG wrong; static SRWLOCK l = SRWLOCK_INIT, q = SRWLOCK_INIT; static CONDITION_VARIABLE some = CONDITION_VARIABLE_INIT, room = CONDITION_VARIABLE_INIT, go = CONDITION_VARIABLE_INIT;
static volatile LONG writes, readers; static long long count; static int box[8], in, out, full; static long long taken; static LONG began; static int open_;
#define CHECK(x) do { if (!(x)) { InterlockedIncrement(&wrong); printf("WRONG line %d: %s\n", __LINE__, #x); fflush(stdout); } } while (0)
static DWORD WINAPI both(void *p) {
    for (int i = 0; i < 60000; i++) {
        if ((i + (int)(INT_PTR)p) % 4) { AcquireSRWLockShared(&l); InterlockedIncrement(&readers); if (writes) InterlockedIncrement(&wrong); InterlockedDecrement(&readers); ReleaseSRWLockShared(&l); }
        else { if (i % 8 || !TryAcquireSRWLockExclusive(&l)) AcquireSRWLockExclusive(&l); if (InterlockedIncrement(&writes) != 1 || readers) InterlockedIncrement(&wrong); count++; InterlockedDecrement(&writes); ReleaseSRWLockExclusive(&l); }
        if (!(i % 5000)) Sleep(0);
    }
    return 0;
}
static DWORD WINAPI maker(void *p) { for (int i = 1; i <= 20000; i++) { AcquireSRWLockExclusive(&q); while (full == 8) if (!SleepConditionVariableSRW(&room, &q, 20000, 0)) { InterlockedIncrement(&wrong); ExitProcess(3); } box[in++ & 7] = i; full++; ReleaseSRWLockExclusive(&q); WakeConditionVariable(&some); } return 0; }
static DWORD WINAPI taker(void *p) { for (int i = 1; i <= 20000; i++) { AcquireSRWLockExclusive(&q); while (!full) if (!SleepConditionVariableSRW(&some, &q, 20000, 0)) { InterlockedIncrement(&wrong); ExitProcess(4); } taken += box[out++ & 7]; full--; WakeConditionVariable(&room); ReleaseSRWLockExclusive(&q); } return 0; }
static DWORD WINAPI waiter(void *p) { AcquireSRWLockShared(&l); InterlockedIncrement(&began); while (!open_) if (!SleepConditionVariableSRW(&go, &l, 20000, CONDITION_VARIABLE_LOCKMODE_SHARED)) { InterlockedIncrement(&wrong); break; } ReleaseSRWLockShared(&l); return 0; }
static void all(int n, LPTHREAD_START_ROUTINE *f) { HANDLE h[16]; for (int i = 0; i < n; i++) h[i] = CreateThread(0, 0, f[i], (void *)(INT_PTR)i, 0, 0); CHECK(WaitForMultipleObjects(n, h, TRUE, 90000) == WAIT_OBJECT_0); for (int i = 0; i < n; i++) CloseHandle(h[i]); }
int main(void) {
    HMODULE m = GetModuleHandleA("msvcrt"); void *(__cdecl *cpy)(void *, const void *, size_t) = (void *)GetProcAddress(m, "memcpy"), *(__cdecl *mov)(void *, const void *, size_t) = (void *)GetProcAddress(m, "memmove"), *(__cdecl *set)(void *, int, size_t) = (void *)GetProcAddress(m, "memset");
    size_t (__cdecl *len)(const char *) = (void *)GetProcAddress(m, "strlen"); int (__cdecl *cmp)(const char *, const char *) = (void *)GetProcAddress(m, "strcmp"), (__cdecl *up)(int) = (void *)GetProcAddress(m, "toupper"), (__cdecl *low)(int) = (void *)GetProcAddress(m, "tolower");
    static unsigned char a[4096], b[4096], c[4096]; int bad = 0;
    for (int n = 0; n < 1100; n += n < 70 ? 1 : 37) for (int off = -40; off <= 40; off++) {
        for (int i = 0; i < 2400; i++) a[i] = b[i] = c[i] = i * 31 + (i >> 8);
        for (int i = 0; i < n; i++) c[600 + off + i] = b[600 + i];
        if (mov(a + 600 + off, a + 600, n) != a + 600 + off) bad++; for (int i = 0; i < 2400; i++) if (a[i] != c[i]) { bad++; break; }
    }
    CHECK(!bad); bad = 0;
    for (int n = 0; n < 1100; n += n < 70 ? 1 : 37) for (int at = 0; at < 17; at++) {
        for (int i = 0; i < 2400; i++) { a[i] = c[i] = 7; b[i] = i * 13; } for (int i = 0; i < n; i++) c[100 + at + i] = b[i + 3]; if (cpy(a + 100 + at, b + 3, n) != a + 100 + at) bad++; for (int i = 0; i < 2400; i++) if (a[i] != c[i]) { bad++; break; }
        for (int i = 0; i < n; i++) c[100 + at + i] = 0xa5; if (set(a + 100 + at, 0x3a5, n) != a + 100 + at) bad++; for (int i = 0; i < 2400; i++) if (a[i] != c[i]) { bad++; break; }
    }
    CHECK(!bad); bad = 0;
    // (a text that ends where memory does)
    char *p = VirtualAlloc(0, 8192, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE); DWORD was; VirtualProtect(p + 4096, 4096, PAGE_NOACCESS, &was);
    for (int n = 0; n < 200; n++) { char *t = p + 4095 - n; for (int i = 0; i < n; i++) t[i] = 'a' + i % 26; t[n] = 0; if (len(t) != (size_t)n) bad++; char u[201]; for (int i = 0; i <= n; i++) u[i] = t[i]; if (cmp(t, u)) bad++; if (n) { u[n - 1]++; if (cmp(t, u) != -1 || cmp(u, t) != 1) bad++; u[n - 1] = (char)200; if (cmp(t, u) != -1) bad++; u[n - 1] = 0; if (cmp(t, u) != 1) bad++; } }
    CHECK(!bad); CHECK(up('a') == 'A' && up('z') == 'Z' && up('{') == '{' && up('`') == '`' && up(-1) == -1 && up(228) == 228 && low('A') == 'a' && low('Z') == 'z' && low('[') == '[' && low('@') == '@' && low(-1) == -1);
    printf("memory and texts\n"); fflush(stdout);
    LPTHREAD_START_ROUTINE e[8] = {both, both, both, both, both, both, both, both}; all(8, e); CHECK(count == 8 * 15000); CHECK(!l.Ptr); printf("reading and writing\n"); fflush(stdout);
    LPTHREAD_START_ROUTINE t[6] = {maker, taker, maker, taker, maker, taker}; all(6, t); CHECK(taken == 3 * (20000LL * 20001 / 2) && !full && !q.Ptr); printf("making and taking\n"); fflush(stdout);
    for (int k = 0; k < 200; k++) { began = open_ = 0; HANDLE h[6]; for (int i = 0; i < 6; i++) h[i] = CreateThread(0, 0, waiter, 0, 0, 0); while (began < 6) Sleep(0); AcquireSRWLockExclusive(&l); open_ = 1; ReleaseSRWLockExclusive(&l); WakeAllConditionVariable(&go); CHECK(WaitForMultipleObjects(6, h, TRUE, 15000) == WAIT_OBJECT_0); for (int i = 0; i < 6; i++) CloseHandle(h[i]); }
    AcquireSRWLockExclusive(&q); CHECK(!TryAcquireSRWLockExclusive(&q) && !TryAcquireSRWLockShared(&q)); CHECK(!SleepConditionVariableSRW(&some, &q, 30, 0) && GetLastError() == ERROR_TIMEOUT); ReleaseSRWLockExclusive(&q); CHECK(TryAcquireSRWLockShared(&q) && TryAcquireSRWLockShared(&q) && !TryAcquireSRWLockExclusive(&q)); ReleaseSRWLockShared(&q); ReleaseSRWLockShared(&q); CHECK(!q.Ptr);
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); return wrong ? 1 : 77;
}
