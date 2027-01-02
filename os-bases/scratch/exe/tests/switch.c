// The smallest 32 bit program: no library at all. Into ours and back, with what 4 bytes, 8 bytes and the stack have to be afterwards.
#include <windows.h>
void start(void) {
    int before, after; DWORD n, s0, s1; LARGE_INTEGER a, b;
    HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE);
    asm volatile("movl %%esp, %0" : "=r"(before));
    for (int i = 0; i < 1000; i++) SetLastError(i);
    asm volatile("movl %%esp, %0" : "=r"(after));
    asm volatile("movl %%fs:0x34, %0" : "=r"(s0)); s1 = GetLastError();
    ULONGLONG t = GetTickCount64(); QueryPerformanceFrequency(&a); b.QuadPart = MulDiv(6, 7, 1);
    int ok = before == after && s0 == 999 && s1 == 999 && t > 0 && a.QuadPart == 10000000 && b.QuadPart == 42;
    WriteFile(out, ok ? "switched\n" : "wrong!!!\n", 9, &n, 0);
    ExitProcess(ok ? 42 : 1);
}
