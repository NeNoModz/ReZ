// Compare the original Genesis shader's half packing with the integer rewrite.
// Build with: c++ -std=c++17 -O3 tools/genesis_half_test.cpp -o /tmp/genesis_half_test
#include <algorithm>
#include <cstdint>
#include <iomanip>
#include <iostream>

namespace {
using std::uint32_t;

uint32_t original(uint32_t bits) {
    const uint32_t magnitude = bits & 2147483647u;
    const uint32_t sign = (bits >> 16u) & 32768u;
    uint32_t packed;
    if (magnitude > 2139095040u) {
        packed = ((magnitude >> 13u) & 1023u) | 32256u;
    } else if (magnitude < 947912704u) {
        const uint32_t exponent = magnitude >> 23u;
        const uint32_t distance = 126u - exponent;
        const uint32_t shift = distance > 31u ? 31u : distance;
        const uint32_t mantissa =
            exponent == 0u ? 0u : ((magnitude & 8388607u) | 8388608u);
        const uint32_t quotient = mantissa >> shift;
        const uint32_t round_bit = shift - 1u;
        const uint32_t sticky = (mantissa & ((1u << round_bit) - 1u)) != 0u;
        packed = quotient + (((mantissa >> round_bit) & 1u) &
                             (sticky | (quotient & 1u)));
    } else {
        const uint32_t biased = magnitude - 939524096u;
        const uint32_t normal = ((biased + 4095u) + ((biased >> 13u) & 1u)) >> 13u;
        packed = magnitude == 2139095040u ? 31744u : (normal >= 31744u ? 31744u : normal);
    }
    return (packed | sign) & 65535u;
}

uint32_t candidate(uint32_t bits) {
    const uint32_t magnitude = bits & 0x7fffffffu;
    const uint32_t sign = (bits >> 16u) & 0x8000u;
    uint32_t packed;
    if (magnitude > 0x7f800000u) {
        packed = ((magnitude >> 13u) & 1023u) | 32256u;
    } else if (magnitude < 0x38800000u) {
        const uint32_t exponent = magnitude >> 23u;
        const uint32_t shift = std::min(125u - exponent, 30u) + 1u;
        const uint32_t mantissa = (magnitude & 0x7fffffu) | 0x800000u;
        // Adding half a unit minus one rounds up above halfway. The parity
        // bit also rounds up an exact tie when the retained quotient is odd.
        // For exponent zero, shift is 31, so the forced mantissa still rounds to zero.
        packed = (mantissa + ((1u << (shift - 1u)) - 1u) +
                  ((mantissa >> shift) & 1u)) >> shift;
    } else {
        const uint32_t biased = magnitude - 939524096u;
        const uint32_t normal = ((biased + 4095u) + ((biased >> 13u) & 1u)) >> 13u;
        packed = magnitude == 2139095040u ? 31744u : (normal >= 31744u ? 31744u : normal);
    }
    return (packed | sign) & 65535u;
}
}  // namespace

int main() {
    uint32_t bits = 0u;
    do {
        const uint32_t expected = original(bits);
        const uint32_t actual = candidate(bits);
        if (expected != actual) {
            std::cerr << std::hex << "input 0x" << bits << ": expected 0x" << expected
                      << ", got 0x" << actual << '\n';
            return 1;
        }
    } while (++bits != 0u);
    std::cout << "Matched all 4294967296 binary32 bit patterns\n";
}
