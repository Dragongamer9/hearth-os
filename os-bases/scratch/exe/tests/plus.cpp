#include <iostream>
#include <map>
#include <string>
#include <thread>
#include <vector>
#include <algorithm>
#include <stdexcept>
int main(int argc, char **) {
    std::map<std::string, int> m{{"one", 1}, {"two", 2}};
    std::vector<int> v{3, 1, 2};
    std::sort(v.begin(), v.end());
    int n = 0;
    std::thread t([&] { n = m["two"] + v[2]; });
    t.join();
    std::cout << "sum " << n << std::endl;
    if (argc > 1) { try { throw std::runtime_error("caught"); } catch (const std::exception &e) { std::cout << e.what() << std::endl; } }
    return 0;
}
