#include <stdio.h>
int main(void) { printf("before\n"); fflush(stdout); *(volatile int *)16 = 1; return 0; }
