// What's different in a 32 bit program: structs, callbacks both ways, numbers with a point, many threads that switch all the time, errors, and old names.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include <process.h>
#include <time.h>
#include <io.h>
#include <sys/timeb.h>
#include <locale.h>

static int wrong = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
static DWORD fs(int at) { DWORD v; asm("movl %%fs:(%1), %0" : "=r"(v) : "r"(at)); return v; }

// each thread: our functions, its own errors, sorting (ours calls it), and numbers, all mixed
static double (__cdecl *power)(double, double); static double (__cdecl *number)(const char *);
static LONG bad = 0, sorted = 0; static CRITICAL_SECTION lock; static int inside = 0;
static int __cdecl up(const void *a, const void *b) { if (fs(0x24) != GetCurrentThreadId()) InterlockedIncrement(&bad); return *(const int *)a - *(const int *)b; }
static unsigned __stdcall brief(void *p) { return (unsigned)(INT_PTR)p * 2; }
static unsigned __stdcall busy(void *p) {
    int me = (int)(INT_PTR)p, v[50]; char t[40]; DWORD tls = TlsAlloc(); TlsSetValue(tls, p);
    for (int k = 0; k < 400; k++) {
        for (int i = 0; i < 50; i++) v[i] = (i * 7919 + me + k) % 101;
        qsort(v, 50, sizeof *v, up);
        for (int i = 1; i < 50; i++) if (v[i - 1] > v[i]) InterlockedIncrement(&bad);
        SetLastError(me * 1000 + k); sprintf(t, "%d.%02d", me, k % 100);
        double d = number(t); if (d < me || d >= me + 1 || power(2, me % 10) != (1 << me % 10)) InterlockedIncrement(&bad);
        if (GetLastError() != (DWORD)(me * 1000 + k) || TlsGetValue(tls) != p) InterlockedIncrement(&bad);
        void *m = malloc(100 + k); if (!m || _msize(m) < 100u + k) InterlockedIncrement(&bad); free(m);
        EnterCriticalSection(&lock); if (++inside != 1) InterlockedIncrement(&bad); inside--; LeaveCriticalSection(&lock);
        InterlockedIncrement(&sorted);
        if (k % 100 == 0) Sleep(0);
    }
    return me;
}

// errors: one that's thrown, a way out past two others, and a longjmp from in there
struct place { struct place *next; void *who; int n; };
static int seen = 0, tidied = 0; static jmp_buf out;
static EXCEPTION_DISPOSITION __cdecl inner(EXCEPTION_RECORD *r, void *f, CONTEXT *c, void *d) { if (r->ExceptionFlags & 6) tidied++; else seen++; return ExceptionContinueSearch; }
static EXCEPTION_DISPOSITION __cdecl outer(EXCEPTION_RECORD *r, void *f, CONTEXT *c, void *d) {
    if (r->ExceptionFlags & 6) return ExceptionContinueSearch;
    if (r->ExceptionCode == 0xE0001234 && r->NumberParameters == 2 && r->ExceptionInformation[1] == 77) { RtlUnwind(f, 0, r, 0); longjmp(out, 5); }
    if (r->ExceptionCode == 0xE0005678) return ExceptionContinueExecution;
    if (r->ExceptionCode == EXCEPTION_INT_DIVIDE_BY_ZERO) { c->Ecx = 3; return ExceptionContinueExecution; }
    if (r->ExceptionCode == EXCEPTION_BREAKPOINT) { c->Eip++; return ExceptionContinueExecution; }
    return ExceptionContinueSearch;
}
#define IN(p, f) struct place p = {0, f, 0}; asm volatile("movl %%fs:0, %%eax; movl %%eax, (%0); movl %0, %%fs:0" : : "r"(&p) : "eax", "memory")
#define OUT(p) asm volatile("movl %0, %%fs:0" : : "r"(p.next) : "memory")
static int asked_first; static LONG WINAPI before(EXCEPTION_POINTERS *p) { asked_first++; if (p->ExceptionRecord->ExceptionCode == 0xE0009999 && p->ExceptionRecord->ExceptionInformation[0] == 5) return EXCEPTION_CONTINUE_EXECUTION; return EXCEPTION_CONTINUE_SEARCH; }
static void __attribute__((noinline)) thrower(void) { IN(a, inner); IN(b, inner); ULONG_PTR w[2] = {1, 77}; RaiseException(0xE0001234, 0, 2, w); printf("WRONG: came back\n"); wrong++; OUT(a); }

int main(void) {
    char b[600]; DWORD n; setvbuf(stdout, 0, _IONBF, 0);
    HMODULE lib = GetModuleHandleA("msvcrt.dll"); power = (void *)GetProcAddress(lib, "pow"); number = (void *)GetProcAddress(lib, "atof");
    CHECK(sizeof(void *) == 4 && power && number && power(2, 0.5) > 1.41421356 && power(2, 0.5) < 1.41421357 && number("-2.25e2") == -225);

    printf("its surroundings\n");
    CHECK(fs(0x18) == (DWORD)NtCurrentTeb() && fs(0x24) == GetCurrentThreadId() && fs(0x20) == GetCurrentProcessId() && (DWORD)&n < fs(4) && (DWORD)&n > fs(8));
    CHECK(*(DWORD *)(fs(0x30) + 8) == (DWORD)GetModuleHandleA(0));
    SYSTEM_INFO si; GetSystemInfo(&si); CHECK(si.dwPageSize == 4096 && si.wProcessorArchitecture == 0 && si.dwAllocationGranularity == 65536 && si.dwNumberOfProcessors > 0);
    GetNativeSystemInfo(&si); CHECK(si.wProcessorArchitecture == PROCESSOR_ARCHITECTURE_AMD64); BOOL w64 = 0; CHECK(IsWow64Process(GetCurrentProcess(), &w64) && w64);
    STARTUPINFOW su; memset(&su, 0xee, sizeof su); GetStartupInfoW(&su); CHECK(su.cb == 68 && su.lpTitle == 0 && su.hStdOutput == GetStdHandle(STD_OUTPUT_HANDLE));
    MEMORYSTATUS ms; GlobalMemoryStatus(&ms); CHECK(ms.dwTotalPhys > 1 << 20 && ms.dwTotalVirtual > 1u << 30);
    MEMORY_BASIC_INFORMATION mi; CHECK(VirtualQuery(main, &mi, sizeof mi) == 28 && mi.AllocationBase == GetModuleHandleA(0) && mi.Type == MEM_IMAGE && mi.State == MEM_COMMIT);
    int pieces = 0; for (char *p = 0; VirtualQuery(p, &mi, sizeof mi) && pieces < 100000; pieces++) { char *q = (char *)mi.BaseAddress + mi.RegionSize; if (q <= p) break; p = q; } CHECK(pieces > 5 && pieces < 100000);
    void *big = VirtualAlloc(0, 200 << 20, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE); CHECK(big && (DWORD)big < 0x80000000); CHECK(VirtualFree(big, 0, MEM_RELEASE));
    CHECK(CreateFileA("C:\\no\\such", GENERIC_READ, 0, 0, OPEN_EXISTING, 0, 0) == INVALID_HANDLE_VALUE);
    CHECK(GetProcAddress(GetModuleHandleA("kernel32"), "RtlUnwind") != 0);

    printf("its library\n");
    sprintf(b, "%d %s %.3f %c %I64d %p %S %*d|%u", -5, "x", 2.5, 'y', 1LL << 33, (void *)0x1234, L"w", 4, 7, 3000000000u); CHECK(!strcmp(b, "-5 x 2.500 y 8589934592 00001234 w    7|3000000000"));
    int i1; double d1; char s1[20]; CHECK(sscanf("12 3.5 word", "%d %lf %19s", &i1, &d1, s1) == 3 && i1 == 12 && d1 == 3.5 && !strcmp(s1, "word"));
    char *end = (char *)1, guard[] = "4567"; CHECK(strtol("123abc", &end, 10) == 123 && !strcmp(end, "abc") && !strcmp(guard, "4567"));
    time_t now = time(0); struct tm *tm = gmtime(&now); CHECK(tm->tm_year > 125 && tm->tm_year < 200); CHECK(mktime(localtime(&now)) == now);
    CHECK(!strcmp(setlocale(LC_ALL, 0), "C") && *localeconv()->decimal_point == '.' && strlen(strerror(2)) > 3);
    FILE *t = tmpfile(); CHECK(t && fputs("hey", t) >= 0); rewind(t); CHECK(getc(t) == 'h' && ftell(t) == 1); fclose(t);
    fprintf(stderr, "to the errors\n"); CHECK(_fileno(stdout) == 1 && _fileno(stderr) == 2);
    char *said = 0; DWORD_PTR args[] = {(DWORD_PTR)"one", 2}; CHECK(FormatMessageA(FORMAT_MESSAGE_ALLOCATE_BUFFER | FORMAT_MESSAGE_FROM_STRING | FORMAT_MESSAGE_ARGUMENT_ARRAY, "%2!d! and %1", 0, 0, (char *)&said, 0, (va_list *)args) && said && strstr(said, "2 and")); LocalFree(said);
    int argc2; LPWSTR *av = CommandLineToArgvW(L"a \"b c\" d", &argc2); CHECK(argc2 == 3 && !wcscmp(av[1], L"b c") && !av[3]); LocalFree(av);

    printf("files read from a place in them\n");
    GetTempPathA(600, b); strcat(b, "old.txt"); HANDLE f = CreateFileA(b, GENERIC_READ | GENERIC_WRITE, 0, 0, CREATE_ALWAYS, FILE_FLAG_DELETE_ON_CLOSE, 0); CHECK(f != INVALID_HANDLE_VALUE && WriteFile(f, "0123456789", 10, &n, 0));
    OVERLAPPED ov; memset(&ov, 0, sizeof ov); ov.Offset = 4; memset(b, 0, 9); CHECK(ReadFile(f, b, 3, &n, &ov) && n == 3 && !strcmp(b, "456") && ov.InternalHigh == 3);
    LARGE_INTEGER by, at; by.QuadPart = -2; CHECK(SetFilePointerEx(f, by, &at, FILE_END) && at.QuadPart == 8); CloseHandle(f);

    printf("short ways\n");
    { HMODULE k = GetModuleHandleA("kernel32"); LONG v = 5; LONG (WINAPI *more)(LONG *) = (void *)GetProcAddress(k, "InterlockedIncrement"), (WINAPI *less)(LONG *) = (void *)GetProcAddress(k, "InterlockedDecrement"), (WINAPI *put)(LONG *, LONG) = (void *)GetProcAddress(k, "InterlockedExchange"), (WINAPI *add)(LONG *, LONG) = (void *)GetProcAddress(k, "InterlockedExchangeAdd"), (WINAPI *swap)(LONG *, LONG, LONG) = (void *)GetProcAddress(k, "InterlockedCompareExchange");
      CHECK(more(&v) == 6 && v == 6 && less(&v) == 5 && put(&v, 9) == 5 && v == 9 && add(&v, -4) == 9 && v == 5 && swap(&v, 1, 4) == 5 && v == 5 && swap(&v, 1, 5) == 5 && v == 1);
      CRITICAL_SECTION c; InitializeCriticalSection(&c); EnterCriticalSection(&c); EnterCriticalSection(&c); CHECK(c.RecursionCount == 2 && TryEnterCriticalSection(&c)); LeaveCriticalSection(&c); LeaveCriticalSection(&c); CHECK(c.RecursionCount == 1 && (DWORD)c.OwningThread == GetCurrentThreadId()); LeaveCriticalSection(&c); CHECK(c.RecursionCount == 0 && !c.OwningThread); DeleteCriticalSection(&c);
      DWORD s[80]; for (int i = 0; i < 80; i++) { s[i] = TlsAlloc(); CHECK(TlsSetValue(s[i], (void *)(0x80000000 + i))); } SetLastError(5); for (int i = 0; i < 80; i++) CHECK(TlsGetValue(s[i]) == (void *)(0x80000000 + i)); CHECK(GetLastError() == 0); for (int i = 0; i < 80; i++) TlsFree(s[i]);
      DWORD cx = 0x11223344, dx = 0x55667788, got, sp, sp2; void *mul = GetProcAddress(k, "MulDiv"); asm volatile("movl %%esp, %3; pushl $2; pushl $3; pushl $10; call *%5; movl %%esp, %4" : "=a"(got), "+c"(cx), "+d"(dx), "=&r"(sp), "=&r"(sp2) : "m"(mul) : "memory"); CHECK(got == 15 && cx == 0x11223344 && dx == 0x55667788 && sp == sp2);
      long long (*ftol)(void) = (void *)GetProcAddress(lib, "_ftol"); DWORD lo, hi; double big = -5000000000.75; asm volatile("fldl %2; call *%3" : "=a"(lo), "=d"(hi) : "m"(big), "r"(ftol) : "ecx", "memory", "st"); CHECK((long long)((unsigned long long)hi << 32 | lo) == -5000000000LL);
      float (__cdecl *root)(float) = (void *)GetProcAddress(lib, "sqrtf"); if (root) CHECK(root(6.25f) == 2.5f); void *(__cdecl *chr)(const void *, int, size_t) = (void *)GetProcAddress(lib, "memchr"); CHECK(chr(b, 300, 0) == 0);
      SetLastError(1234); CHECK(lstrlenA("abc") == 3 && GetLastError() == 1234 && fs(0x34) == 1234); }

    printf("many threads\n");
    InitializeCriticalSection(&lock); HANDLE th[16]; for (int i = 0; i < 16; i++) th[i] = (HANDLE)_beginthreadex(0, 0, busy, (void *)(INT_PTR)(i + 1), 0, 0);
    CHECK(WaitForMultipleObjects(16, th, TRUE, 60000) == WAIT_OBJECT_0); for (int i = 0; i < 16; i++) { GetExitCodeThread(th[i], &n); CHECK(n == (DWORD)i + 1); CloseHandle(th[i]); } CHECK(bad == 0 && sorted == 6400);

    int good = 0; for (int i = 0; i < 3000; i++) { HANDLE h = (HANDLE)_beginthreadex(0, 0, brief, (void *)(INT_PTR)i, 0, 0); if (WaitForSingleObject(h, 20000) == WAIT_OBJECT_0 && GetExitCodeThread(h, &n) && n == (DWORD)i * 2) good++; CloseHandle(h); } CHECK(good == 3000);
    DWORD t0 = GetTickCount(); for (int i = 0; i < 1000000; i++) n += GetACP(); CHECK(n); printf("a million calls into 64 bit and back: %lu ms\n", GetTickCount() - t0);

    printf("names and times of 4 bytes\n");
    { struct _finddata32_t d; intptr_t h = _findfirst32("old*.exe", &d); CHECK(h != -1 && !_strnicmp(d.name, "old", 3) && d.size > 1000 && d.time_write > 1700000000); while (!_findnext32(h, &d)) ; _findclose(h); CHECK(_findfirst32("nothing.like.it", &d) == -1);
      struct __timeb32 now; _ftime32(&now); CHECK(now.time > 1700000000 && now.millitm < 1000); wchar_t w[6]; CHECK(_snwprintf_s(w, 6, _TRUNCATE, L"%d", 1234) == 4 && !wcscmp(w, L"1234")); }

    printf("errors\n");
    DWORD list = fs(0);
    { IN(o, outer); if (!setjmp(out)) { thrower(); } else seen += 100; CHECK(fs(0) == (DWORD)&o); CHECK(seen == 102 && tidied == 2); RaiseException(0xE0005678, 0, 0, 0);
      int q; asm volatile("movl $12, %%eax; xorl %%edx, %%edx; xorl %%ecx, %%ecx; divl %%ecx" : "=a"(q) : : "ecx", "edx"); CHECK(q == 4); asm volatile("int3"); OUT(o); }
    CHECK(fs(0) == list);
    { void *v = AddVectoredExceptionHandler(1, before); ULONG_PTR five = 5; CHECK(v); RaiseException(0xE0009999, 0, 1, &five); CHECK(asked_first == 1);
      IN(o, outer); RaiseException(0xE0005678, 0, 0, 0); OUT(o); CHECK(asked_first == 2); CHECK(RemoveVectoredExceptionHandler(v) && !RemoveVectoredExceptionHandler(v)); }

    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    return wrong ? 1 : 78;
}
