// Threads that are stopped, looked at, sent elsewhere and let go on: what programs do that clean up their own memory.
#include <windows.h>
#include <process.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN64
#define IP Rip
#define SP Rsp
#define COUNTER Rbx
#else
#define IP Eip
#define SP Esp
#define COUNTER Ebx
#endif

static int wrong;
#define CHECK(x) do { SetLastError(0); if (!(x)) { wrong++; printf("line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
static volatile LONG over, went; static volatile LONGLONG count[8]; static HANDLE never, real; static CRITICAL_SECTION held; static BYTE *from, *to;

static DWORD WINAPI counts(void *n) { while (!over) count[(INT_PTR)n]++; return 5; }
static DWORD WINAPI asks(void *n) { while (!over) { void *p = malloc(100 + count[(INT_PTR)n] % 5000); memset(p, 1, 100); free(p); HANDLE h = CreateEventA(0, 0, 0, 0); SetEvent(h); CloseHandle(h); count[(INT_PTR)n]++; } return 0; }
static DWORD WINAPI sleeps(void *n) { Sleep(600); return 6; }
static DWORD WINAPI waits(void *n) { return WaitForSingleObject(never, INFINITE) == WAIT_OBJECT_0 ? 7 : 8; }
static DWORD WINAPI locked(void *n) { EnterCriticalSection(&held); LeaveCriticalSection(&held); return 9; }
static DWORD WINAPI standing(void *n) { SuspendThread(GetCurrentThread()); went = 1; return 10; }
static DWORD WINAPI known(void *n) { DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &real, 0, FALSE, DUPLICATE_SAME_ACCESS); went = 2; while (!over) Sleep(1); return 11; }
// (a number that can be found again in a register, and a place to be sent to)
static DWORD WINAPI holds(void *n) { went = 3; 
#ifdef _WIN64
    __asm__ volatile("movabs $0x1234567890abcdef, %%rbx\n1: pause\n jmp 1b" : : : "rbx");
#else
    __asm__ volatile("movl $0x12345678, %%ebx\n1: pause\n jmp 1b" : : : "ebx");
#endif
    return 0; }
static void elsewhere(void) { went = 4; ExitThread(12); }
static int inside(ULONG_PTR p) { return p >= (ULONG_PTR)from && p < (ULONG_PTR)to; }
static DWORD ended(HANDLE h) { DWORD c = 0; if (WaitForSingleObject(h, 9000)) return 999; GetExitCodeThread(h, &c); CloseHandle(h); return c; }
static BOOL looked(HANDLE h, CONTEXT *c) { memset(c, 0, sizeof *c); c->ContextFlags = CONTEXT_FULL; return GetThreadContext(h, c); }

int main(void) {
    setvbuf(stdout, 0, _IONBF, 0); from = (BYTE *)GetModuleHandleA(0); to = from + ((IMAGE_NT_HEADERS *)(from + ((IMAGE_DOS_HEADER *)from)->e_lfanew))->OptionalHeader.SizeOfImage;
    never = CreateEventA(0, TRUE, FALSE, 0); InitializeCriticalSection(&held); CONTEXT c; HANDLE t[8];
    // one that counts stands still, as often as it was told
    HANDLE a = CreateThread(0, 0, counts, 0, 0, 0); while (!count[0]) Sleep(1); CHECK(SuspendThread(a) == 0 && SuspendThread(a) == 1); LONGLONG n = count[0]; Sleep(30); CHECK(count[0] == n); CHECK(looked(a, &c) && inside(c.IP) && c.SP && !inside(c.SP));
    CHECK(ResumeThread(a) == 2); Sleep(30); CHECK(count[0] == n); CHECK(ResumeThread(a) == 1); Sleep(30); CHECK(count[0] != n); CHECK(ResumeThread(a) == 0);
    // its registers are its own, and it can be sent elsewhere
    HANDLE h = CreateThread(0, 0, holds, 0, 0, 0); while (went != 3) Sleep(1); Sleep(5); CHECK(SuspendThread(h) == 0 && looked(h, &c) && inside(c.IP)); CHECK(c.COUNTER == (sizeof(void *) == 8 ? (ULONG_PTR)0x1234567890abcdefULL : 0x12345678));
    c.IP = (ULONG_PTR)elsewhere; c.SP = (c.SP & ~(ULONG_PTR)15) - 256 - sizeof(void *); CHECK(SetThreadContext(h, &c) && ResumeThread(h) == 1); CHECK(ended(h) == 12 && went == 4);
    // while it waits, in every way
    EnterCriticalSection(&held); HANDLE w[3] = {CreateThread(0, 0, sleeps, 0, 0, 0), CreateThread(0, 0, waits, 0, 0, 0), CreateThread(0, 0, locked, 0, 0, 0)}; Sleep(50); for (int i = 0; i < 3; i++) { CHECK(SuspendThread(w[i]) == 0 && looked(w[i], &c) && c.SP); } SetEvent(never); LeaveCriticalSection(&held); Sleep(30); for (int i = 0; i < 3; i++) CHECK(WaitForSingleObject(w[i], 0) == WAIT_TIMEOUT && ResumeThread(w[i]) == 1); CHECK(ended(w[0]) == 6 && ended(w[1]) == 7 && ended(w[2]) == 9);
    // made standing, standing by itself, and known by a real handle and its number
    went = 0; h = CreateThread(0, 0, standing, 0, CREATE_SUSPENDED, 0); CHECK(looked(h, &c)); Sleep(20); CHECK(SuspendThread(h) == 1 && ResumeThread(h) == 2 && ResumeThread(h) == 1); DWORD k = 0; for (int i = 0; i < 500 && !k; i++) { Sleep(2); k = ResumeThread(h); } CHECK(k == 1 && ended(h) == 10 && went == 1);
    DWORD id; h = CreateThread(0, 0, known, 0, 0, &id); while (went != 2) Sleep(1); CHECK(real && real != GetCurrentThread() && GetThreadId(real) == id && SuspendThread(real) == 0 && ResumeThread(h) == 1); HANDLE o = OpenThread(THREAD_ALL_ACCESS, FALSE, id); CHECK(o && GetThreadId(o) == id && SuspendThread(o) == 0 && ResumeThread(o) == 1); CloseHandle(o); CHECK(!OpenThread(THREAD_ALL_ACCESS, FALSE, 1)); CHECK(looked(GetCurrentThread(), &c) && c.SP > (ULONG_PTR)&c - 100000 && c.SP < (ULONG_PTR)&c + 100000);
    // ended by another: one that counts, one that waits, one that never began; what they held is free again for who comes next
    { HANDLE e = CreateEventA(0, TRUE, FALSE, 0), x; DWORD n2 = 0; never = e; x = CreateThread(0, 0, counts, (void *)7, 0, 0); while (!count[7]) Sleep(1); CHECK(TerminateThread(x, 21) && ended(x) == 21); LONGLONG c7 = count[7]; Sleep(20); CHECK(count[7] == c7);
      x = CreateThread(0, 0, waits, 0, 0, 0); Sleep(20); CHECK(TerminateThread(x, 22) && ended(x) == 22); went = 0; x = CreateThread(0, 0, standing, 0, CREATE_SUSPENDED, 0); CHECK(TerminateThread(x, 23) && ended(x) == 23 && !went); x = CreateThread(0, 0, waits, 0, 0, 0); Sleep(20); SetEvent(e); CHECK(ended(x) == 7); }
    // all of them over and over, while they're busy in our own code: nobody may be left holding what we need ourselves
    for (int i = 1; i < 7; i++) t[i] = CreateThread(0, 0, i < 3 ? counts : asks, (void *)(INT_PTR)i, 0, 0); DWORD begin = GetTickCount(); int rounds = 0; for (; rounds < 400 && GetTickCount() - begin < 20000; rounds++) { int bad = 0; for (int i = 1; i < 7; i++) bad += SuspendThread(t[i]) != 0; LONGLONG sum = 0, again = 0; for (int i = 1; i < 7; i++) { bad += !looked(t[i], &c) || !c.SP; sum += count[i]; } void *p[50]; for (int i = 0; i < 50; i++) p[i] = malloc(1000 * i + 1); for (int i = 0; i < 50; i++) free(p[i]); CloseHandle(CreateEventA(0, 0, 0, 0)); for (int i = 1; i < 7; i++) again += count[i]; bad += again != sum; for (int i = 1; i < 7; i++) bad += ResumeThread(t[i]) != 1; if (bad) { printf("%d of them went wrong in round %d\n", bad, rounds); CHECK(!"all of them stand"); break; } }
    printf("%d rounds of 6 threads in %lu ms\n", rounds, GetTickCount() - begin); CHECK(rounds >= 20); for (int i = 1; i < 7; i++) CHECK(count[i] > 0);
    over = 1; for (int i = 1; i < 7; i++) CHECK(ended(t[i]) == (i < 3 ? 5u : 0u)); CHECK(ended(h) == 11 && WaitForSingleObject(real, 0) == WAIT_OBJECT_0 && ended(a) == 5); CHECK(SuspendThread(real) == (DWORD)-1);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 72;
}
