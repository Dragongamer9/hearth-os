// What a call costs: each one a million times and more, the best of several rounds, in nanoseconds. The same program is built for 32 and for 64 bit.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
static double now(void) { LARGE_INTEGER a, f; QueryPerformanceCounter(&a); QueryPerformanceFrequency(&f); return (double)a.QuadPart / f.QuadPart * 1e9; }
static volatile double sum; static volatile unsigned got; static int asked; static CRITICAL_SECTION lock; static DWORD slot;
static int __cdecl before(const void *a, const void *b) { asked++; return *(const int *)a - *(const int *)b; }
#define COST(name, n, ...) do { double best = 1e9; for (int k = 0; k < 9; k++) { double t = now(); for (int i = 0; i < (n); i++) { __VA_ARGS__; } t = (now() - t) / (n); if (t < best) best = t; } printf("%s %.1f | ", name, best); fflush(stdout); } while (0)
int main(void) {
    HMODULE k = GetModuleHandleA("kernel32"), m = GetModuleHandleA("msvcrt"); enum { N = 200000 };
    #define HAD(r, how, lib, f, ...) r (how *f##_)(__VA_ARGS__) = (void *)GetProcAddress(lib, #f); if (!f##_) { printf("no %s\n", #f); return 1; }
    HAD(UINT, WINAPI, k, GetACP, void) HAD(int, WINAPI, k, lstrlenA, const char *) HAD(int, WINAPI, k, MulDiv, int, int, int) HAD(void, WINAPI, k, SetLastError, DWORD) HAD(DWORD, WINAPI, k, GetLastError, void)
    HAD(double, __cdecl, m, floor, double) HAD(double, __cdecl, m, pow, double, double) HAD(void *, __cdecl, m, memchr, const void *, int, size_t) HAD(ULONGLONG, WINAPI, k, VerSetConditionMask, ULONGLONG, DWORD, BYTE) HAD(DWORD, WINAPI, k, GetTickCount, void)
#ifndef _WIN64
    HAD(LONG, WINAPI, k, InterlockedIncrement, LONG *)
#endif
    HAD(void *, __cdecl, m, memcpy, void *, const void *, size_t) HAD(size_t, __cdecl, m, strlen, const char *)
    SRWLOCK s = SRWLOCK_INIT; CONDITION_VARIABLE v0 = CONDITION_VARIABLE_INIT; static char from[4096], to[4096]; memset(from, 'a', 200);
    InitializeCriticalSection(&lock); slot = TlsAlloc(); TlsSetValue(slot, (void *)77); LONG c = 0;
    printf("TIMES %d bit, ns each: ", (int)sizeof(void *) * 8);
    COST("GetACP()", N, got += GetACP_()); COST("lstrlenA(1)", N, got += lstrlenA_("four")); COST("MulDiv(3)", N, got += MulDiv_(i, 3, 2)); COST("memchr(3, an address back)", N, got += memchr_("four", 'r', 4) != 0);
    COST("VerSetConditionMask(8 bytes, and back)", N, got += VerSetConditionMask_(1, 2, 3)); COST("floor(1 with a point)", N, sum += floor_(i + .5)); COST("pow(2)", N, sum += pow_(2, i & 7));
    COST("SetLastError", N, SetLastError_(i)); COST("GetLastError", N, got += GetLastError_()); COST("TlsGetValue", N, got += (DWORD_PTR)TlsGetValue(slot)); COST("Enter and LeaveCriticalSection", N, EnterCriticalSection(&lock); LeaveCriticalSection(&lock));
#ifndef _WIN64
    COST("InterlockedIncrement", N, got += InterlockedIncrement_(&c));
#endif
    COST("memcpy(16)", N, memcpy_(to, from, 16)); COST("memcpy(200)", N, memcpy_(to, from, 200)); COST("memcpy(4096)", N, memcpy_(to, from, 4096)); COST("strlen(200)", N, got += strlen_(from)); COST("Acquire and ReleaseSRWLockExclusive", N, AcquireSRWLockExclusive(&s); ReleaseSRWLockExclusive(&s)); COST("WakeAllConditionVariable", N, WakeAllConditionVariable(&v0));
    COST("GetTickCount", N, got += GetTickCount_());
    static int v[1000]; asked = 0; double best = 1e9; for (int r = 0; r < 200; r++) { for (int i = 0; i < 1000; i++) v[i] = i * 7919 % 1000; asked = 0; double t = now(); qsort(v, 1000, 4, before); t = (now() - t) / asked; if (t < best) best = t; } for (int i = 0; i < 1000; i++) if (v[i] != i) { printf("not sorted\n"); return 1; }
    printf("calling back (qsort) %.1f\n", best);
    return GetTickCount_() ? 77 : 1;
}
