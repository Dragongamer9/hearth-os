#include <iostream>
#include <stdexcept>
// C++ exceptions cross libgcc_s and libstdc++, which a wrong 32-bit set gets wrong first.
int main() { try { throw std::runtime_error("hello from a 32-bit C++ program"); } catch (const std::exception &e) { std::cout << e.what() << "\n"; } return 0; }
