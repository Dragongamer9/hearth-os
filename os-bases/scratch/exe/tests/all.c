// Asks for many things the way an ordinary Windows program does, checks each answer itself, and says which were wrong.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include <math.h>
#include <time.h>
#include <process.h>

static int wrong = 0, loud = 0;
#define CHECK(x) do { if (loud) printf("%d ", __LINE__); if (!(x)) { wrong++; printf("WRONG line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)

__declspec(dllimport) int twice(int);
static __thread int own = 7;
static CRITICAL_SECTION lock;
static int count = 0;
static HANDLE go;
static DWORD WINAPI work(LPVOID n) { WaitForSingleObject(go, INFINITE); own += (int)(INT_PTR)n; for (int i = 0; i < 10000; i++) { EnterCriticalSection(&lock); count++; LeaveCriticalSection(&lock); } if (n == (LPVOID)3) ExitThread(33); return own; }
static int down(const void *a, const void *b) { return *(const int *)b - *(const int *)a; }
static jmp_buf there;
static void away(int n) { if (n == 0) longjmp(there, 42); away(n - 1); }
static int at_end = 0;
static void last(void) { printf("the end\n"); }

// (gcc has no __try: what it has is the same thing underneath)
static int tidied = 0;
#ifdef __i386__
// (32 bit: a list on the stack that begins at fs:[0])
static EXCEPTION_DISPOSITION __cdecl __attribute__((used)) ours(struct _EXCEPTION_RECORD *r, void *frame, struct _CONTEXT *c, void *d) {
    if (r->ExceptionFlags & 6) { tidied++; return ExceptionContinueSearch; }
    if (r->ExceptionCode == EXCEPTION_ACCESS_VIOLATION && r->ExceptionInformation[1] == 16) { c->Eax = (DWORD)&tidied; tidied += 2; return ExceptionContinueExecution; }
    return ExceptionContinueSearch;
}
int fixed(void);
asm(".text\n.globl _fixed\n_fixed:\npushl $_ours\npushl %fs:0\nmovl %esp, %fs:0\nmovl $16, %eax\nmovl (%eax), %eax\nincl %eax\npopl %fs:0\naddl $4, %esp\nret\n");
#else
static EXCEPTION_DISPOSITION __attribute__((used)) ours(struct _EXCEPTION_RECORD *r, void *frame, struct _CONTEXT *c, void *d) {
    if (r->ExceptionFlags & 6) { tidied++; return ExceptionContinueSearch; }
    if (r->ExceptionCode == EXCEPTION_ACCESS_VIOLATION) { c->Rax = (DWORD64)&tidied; tidied += 2; return ExceptionContinueExecution; }
    return ExceptionContinueSearch;
}
int fixed(void);
asm(".text\n.globl fixed\n.def fixed; .scl 2; .type 32; .endef\n.seh_proc fixed\nfixed:\nsubq $40, %rsp\n.seh_stackalloc 40\n.seh_endprologue\n.seh_handler ours, @except, @unwind\nmovq $16, %rax\nmovl (%rax), %eax\nincl %eax\naddq $40, %rsp\nret\n.seh_endproc\n");
#endif
static int caught(void) { return fixed(); }

int main(int argc, char **argv) {
    char b[600]; WCHAR w[300]; DWORD n;
    setvbuf(stdout, 0, _IONBF, 0);
    loud = getenv("LOUD") != 0;
    atexit(last);
    CHECK(argc == 4 && !strcmp(argv[1], "one") && !strcmp(argv[2], "two words") && !strcmp(argv[3], "say \"hi\""));
    CHECK(strstr(argv[0], "all.exe") && argv[0][1] == ':');
    CHECK(twice(21) == 42);

    // texts
    printf("texts\n");
    sprintf(b, "%5d|%-5s|%05.1f|%x|%I64d|%S", 42, "ab", 3.14159, 255, 1LL << 40, L"wide");
    CHECK(!strcmp(b, "   42|ab   |003.1|ff|1099511627776|wide"));
    CHECK(atoi("-12x") == -12 && strtoul("ff", 0, 16) == 255 && fabs(strtod("2.5e3", 0) - 2500) < 1e-9);
    int a, c; CHECK(sscanf("7 8", "%d %d", &a, &c) == 2 && a == 7 && c == 8);
    n = MultiByteToWideChar(CP_UTF8, 0, "h\xc3\xa9", -1, w, 300); CHECK(n == 3 && w[1] == 0xe9);
    CHECK(WideCharToMultiByte(CP_UTF8, 0, w, -1, b, 600, 0, 0) == 4 && !strcmp(b, "h\xc3\xa9"));
    CHECK(CompareStringW(LOCALE_USER_DEFAULT, NORM_IGNORECASE, L"ABC", -1, L"abc", -1) == CSTR_EQUAL);
    CHECK(_stricmp("HeLLo", "hello") == 0 && wcslen(L"four") == 4);

    // memory
    printf("memory\n");
    char *p = VirtualAlloc(0, 1 << 20, MEM_RESERVE, PAGE_NOACCESS); CHECK(p && ((size_t)p & 0xffff) == 0);
    CHECK(VirtualAlloc(p + 8192, 100, MEM_COMMIT, PAGE_READWRITE) == p + 8192); p[8192] = 5; CHECK(p[8192] == 5);
    MEMORY_BASIC_INFORMATION m; CHECK(VirtualQuery(p + 8192, &m, sizeof m) && m.Protect == PAGE_READWRITE && m.State == MEM_COMMIT);
    DWORD was; CHECK(VirtualProtect(p + 8192, 1, PAGE_READONLY, &was) && was == PAGE_READWRITE); CHECK(VirtualFree(p, 0, MEM_RELEASE));
    char *h = HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, 100); CHECK(h && h[99] == 0 && HeapSize(GetProcessHeap(), 0, h) == 100);
    h = HeapReAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, h, 5000); CHECK(h && h[4999] == 0); CHECK(HeapFree(GetProcessHeap(), 0, h));

    // files and folders
    printf("files and folders\n");
    CHECK(GetTempPathA(600, b) > 3); CHECK(SetCurrentDirectoryA(b));
    CHECK(CreateDirectoryA("try", 0)); CHECK(!CreateDirectoryA("try", 0) && GetLastError() == ERROR_ALREADY_EXISTS);
    HANDLE f = CreateFileA("try\\One.txt", GENERIC_READ | GENERIC_WRITE, 0, 0, CREATE_NEW, 0, 0); CHECK(f != INVALID_HANDLE_VALUE);
    CHECK(WriteFile(f, "hello there", 11, &n, 0) && n == 11); CHECK(GetFileSize(f, 0) == 11);
    CHECK(SetFilePointer(f, 6, 0, FILE_BEGIN) == 6); memset(b, 0, 9); CHECK(ReadFile(f, b, 50, &n, 0) && n == 5 && !strcmp(b, "there"));
    HANDLE map = CreateFileMappingA(f, 0, PAGE_READWRITE, 0, 0, 0); char *v = MapViewOfFile(map, FILE_MAP_WRITE, 0, 0, 0); CHECK(v && v[0] == 'h'); v[0] = 'H'; CHECK(UnmapViewOfFile(v)); CloseHandle(map); CHECK(CloseHandle(f));
    CHECK(GetFileAttributesA("TRY\\one.TXT") == FILE_ATTRIBUTE_ARCHIVE); CHECK(GetFileAttributesA("nothing") == INVALID_FILE_ATTRIBUTES && GetLastError() == ERROR_FILE_NOT_FOUND);
    FILE *t = fopen("try/two.txt", "w"); CHECK(t); fprintf(t, "line %d\nlast\n", 1); fclose(t);
    t = fopen("try/two.txt", "rb"); n = fread(b, 1, 600, t); CHECK(n == 14 && b[6] == '\r'); fclose(t);
    t = fopen("try/two.txt", "r"); CHECK(fgets(b, 600, t) && !strcmp(b, "line 1\n")); CHECK(fgetc(t) == 'l'); fseek(t, 0, SEEK_SET); CHECK(fgetc(t) == 'l' && ftell(t) == 1); fclose(t);
    WIN32_FIND_DATAA d; f = FindFirstFileA("try\\*.txt", &d); CHECK(f != INVALID_HANDLE_VALUE); n = 1; while (FindNextFileA(f, &d)) n++; CHECK(n == 2 && GetLastError() == ERROR_NO_MORE_FILES); FindClose(f);
    CHECK(MoveFileA("try\\One.txt", "try\\Three.txt")); CHECK(!RemoveDirectoryA("try") && GetLastError() == ERROR_DIR_NOT_EMPTY);
    CHECK(DeleteFileA("try\\three.txt") && DeleteFileA("try\\two.txt") && RemoveDirectoryA("try"));
    CHECK(GetFullPathNameA("C:\\a\\..\\b", 600, b, 0) && !strcmp(b, "C:\\b"));
    CHECK(GetEnvironmentVariableA("USERPROFILE", b, 600) && b[1] == ':'); SetEnvironmentVariableA("MINE", "x"); CHECK(GetEnvironmentVariableA("mine", b, 600) == 1 && !GetEnvironmentVariableA("NOT_THERE", b, 600));

    // threads
    printf("threads\n");
    InitializeCriticalSection(&lock); go = CreateEventA(0, TRUE, FALSE, 0); HANDLE th[4]; DWORD sum = 0;
    for (INT_PTR i = 0; i < 4; i++) th[i] = CreateThread(0, 0, work, (LPVOID)i, 0, 0);
    CHECK(WaitForSingleObject(th[0], 20) == WAIT_TIMEOUT);
    { ULONGLONG made, over, kern, mine = 0, its = 1, now; FILETIME f; for (volatile int i = 0; mine < 1000000 && i < 2000000000; i++) if (!(i & 0xfffff)) CHECK(GetThreadTimes(GetCurrentThread(), (FILETIME *)&made, (FILETIME *)&over, (FILETIME *)&kern, (FILETIME *)&mine)); GetSystemTimeAsFileTime(&f); now = *(ULONGLONG *)&f; CHECK(mine >= 1000000 && made < now && now - made < 6000000000ull); CHECK(GetThreadTimes(th[0], (FILETIME *)&made, (FILETIME *)&over, (FILETIME *)&kern, (FILETIME *)&its) && its < 500000 && made < now); CHECK(!GetThreadTimes(go, (FILETIME *)&made, (FILETIME *)&over, (FILETIME *)&kern, (FILETIME *)&its)); }
    SetEvent(go); CHECK(WaitForMultipleObjects(4, th, TRUE, 20000) == WAIT_OBJECT_0);
    for (int i = 0; i < 4; i++) { GetExitCodeThread(th[i], &n); sum += n; CloseHandle(th[i]); }
    CHECK(count == 40000 && own == 7 && sum == 7 + 8 + 9 + 33);
    HANDLE s = CreateSemaphoreA(0, 1, 2, 0); CHECK(WaitForSingleObject(s, 0) == WAIT_OBJECT_0 && WaitForSingleObject(s, 0) == WAIT_TIMEOUT && ReleaseSemaphore(s, 2, 0) && !ReleaseSemaphore(s, 1, 0));
    HANDLE mu = CreateMutexA(0, TRUE, "ours"); HANDLE m2 = CreateMutexA(0, FALSE, "ours"); CHECK(GetLastError() == ERROR_ALREADY_EXISTS && WaitForSingleObject(m2, 0) == WAIT_OBJECT_0 && ReleaseMutex(mu) && ReleaseMutex(mu) && !ReleaseMutex(mu));
    DWORD tls = TlsAlloc(); CHECK(TlsSetValue(tls, &n) && TlsGetValue(tls) == &n);

    // and the rest
    printf("and the rest\n");
    int l[] = {3, 9, 1, 7, 5}; qsort(l, 5, sizeof *l, down); CHECK(l[0] == 9 && l[1] == 7 && l[4] == 1);
    volatile int from = setjmp(there); if (from == 0) away(5); CHECK(from == 42);
    CHECK(fabs(pow(2, 0.5) - 1.41421356) < 1e-6 && fabs(sin(1) - 0.841470985) < 1e-8);
    SYSTEMTIME st; GetSystemTime(&st); FILETIME ft; SystemTimeToFileTime(&st, &ft); SYSTEMTIME s2; FileTimeToSystemTime(&ft, &s2); CHECK(st.wYear > 2025 && s2.wMinute == st.wMinute && s2.wDayOfWeek == st.wDayOfWeek);
    time_t zero = 86400; CHECK(gmtime(&zero)->tm_mday == 2);
    LARGE_INTEGER q1, q2, fr; QueryPerformanceFrequency(&fr); QueryPerformanceCounter(&q1); Sleep(30); QueryPerformanceCounter(&q2); CHECK((q2.QuadPart - q1.QuadPart) * 1000 / fr.QuadPart >= 29);
    HMODULE k = GetModuleHandleA("kernel32.dll"); DWORD (WINAPI *pid)(void) = (void *)GetProcAddress(k, "GetCurrentProcessId"); CHECK(pid && pid() == GetCurrentProcessId() && !GetProcAddress(k, "NoSuchThing") && !LoadLibraryA("nothing.dll"));
    char *said; CHECK(FormatMessageA(FORMAT_MESSAGE_ALLOCATE_BUFFER | FORMAT_MESSAGE_FROM_SYSTEM, 0, 2, 0, (char *)&said, 0, 0) && strstr(said, "cannot find the file")); LocalFree(said);

    // errors thrown and caught
    printf("errors\n");
    CHECK(caught() == 3);

    // another program, its words read through a pipe
    printf("another program, its words read through a pipe\n");
    HANDLE r, wr; SECURITY_ATTRIBUTES sa = {sizeof sa, 0, TRUE}; CHECK(CreatePipe(&r, &wr, &sa, 0)); STARTUPINFOA si = {sizeof si}; PROCESS_INFORMATION pi; si.dwFlags = STARTF_USESTDHANDLES; si.hStdOutput = wr; si.hStdError = wr;
    GetModuleFileNameA(0, b, 600); strcpy(strrchr(b, '\\') + 1, "small.exe"); char line[700]; sprintf(line, "\"%s\" \"a b\"", b);
    CHECK(CreateProcessA(0, line, 0, 0, TRUE, 0, 0, 0, &si, &pi)); CloseHandle(wr); memset(b, 0, 600); DWORD all = 0; while (ReadFile(r, b + all, 500 - all, &n, 0) && n) all += n;
    CHECK(!strcmp(b, "small: a b\n")); CHECK(WaitForSingleObject(pi.hProcess, 20000) == WAIT_OBJECT_0 && GetExitCodeProcess(pi.hProcess, &n) && n == 9);

    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    return wrong ? 1 : 77;
}
