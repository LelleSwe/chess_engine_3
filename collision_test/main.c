#include "xoroshiro.c"
#include <stdio.h>

int main() {
   s[0] = 1240529072523573827ull;
   s[1] = 3483505982543541839ull;

   for (int i = 0; i < 7000; i++) {
      uint64_t w = next();
      printf("%llu\n", w);
   }
   return 0;
}
