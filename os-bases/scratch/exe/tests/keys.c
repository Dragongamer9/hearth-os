// What a program sees of the terminal it runs in. keys.py is who types.
#include <windows.h>
#include <conio.h>
#include <stdio.h>
#include <string.h>
int main(int argc, char **argv) {
    HANDLE in = GetStdHandle(STD_INPUT_HANDLE), out = GetStdHandle(STD_OUTPUT_HANDLE); DWORD m, n; CONSOLE_SCREEN_BUFFER_INFO i; INPUT_RECORD r; char b[100];
    if (!GetConsoleMode(in, &m) || !GetConsoleScreenBufferInfo(out, &i)) { printf("no terminal\n"); return 2; }
    printf("size %d %d\n", i.dwSize.X, i.dwSize.Y); COORD c = {4, 6}; SetConsoleCursorPosition(out, c); GetConsoleScreenBufferInfo(out, &i); printf("at %d %d\n", i.dwCursorPosition.X, i.dwCursorPosition.Y);
    printf("line?\n"); fflush(stdout); if (fgets(b, 100, stdin)) printf("got %s", b);
    printf("key?\n"); int k = _getch(); printf("key %d\n", k); k = _getch(); printf("key %d", k); printf(" %d\n", _getch());
    SetConsoleMode(in, ENABLE_WINDOW_INPUT); printf("records?\n"); fflush(stdout); if (WaitForSingleObject(in, 5000) != WAIT_OBJECT_0) printf("nothing came\n");
    for (int got = 0; got < 3;) { ReadConsoleInputW(in, &r, 1, &n); if (r.EventType == KEY_EVENT && r.Event.KeyEvent.bKeyDown) { printf("record %x %d %lx\n", r.Event.KeyEvent.wVirtualKeyCode, r.Event.KeyEvent.uChar.UnicodeChar, r.Event.KeyEvent.dwControlKeyState); got++; } }
    SetConsoleMode(in, m); printf("line?\n"); fflush(stdout); WCHAR w[50]; ReadConsoleW(in, w, 50, &n, 0); printf("wide %lu %d\n", n, w[0]);
    SetConsoleTextAttribute(out, FOREGROUND_RED); WriteConsoleW(out, L"r\x00e9" L"d\n", 4, &n, 0); printf("end %lu\n", n); return 7;
}
