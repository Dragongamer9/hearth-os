// Asks for something that isn't here: it has to be said by name, not crash.
#include <windows.h>
int main(void) { return MessageBoxA(0, "hi", "there", 0); }
