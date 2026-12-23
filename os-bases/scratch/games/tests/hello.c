#include <stdio.h>
int main(void) { printf("hello from a %d-bit C program\n", (int)sizeof(void *) * 8); return sizeof(void *) == 4 ? 0 : 1; }
