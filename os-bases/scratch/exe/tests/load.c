// Opens each .dll it's told and says which came.
#include <windows.h>
#include <stdio.h>
int main(int argc, char **argv) { int bad = 0; for (int i = 1; i < argc; i++) { HMODULE m = LoadLibraryA(argv[i]); printf("%s %s\n", argv[i], m ? "opens" : "doesn't open"); bad += !m; } return bad; }
