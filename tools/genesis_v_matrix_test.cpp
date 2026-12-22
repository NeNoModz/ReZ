// Verify the changed normal-number arm even for values that would select
// the unchanged denormal/NaN arms. No host floating point is involved.
#include <algorithm>
#include <cstdint>
#include <iostream>
using std::uint32_t;

static uint32_t previous(uint32_t bits) {
    const uint32_t biased = (bits & 0x7fffffffu) - 0x38000000u;
    const uint32_t rounded = (biased + 4095u + ((biased >> 13) & 1u)) >> 13;
    return rounded >= 31744u ? 31744u : rounded;
}

static uint32_t candidate(uint32_t bits) {
    const uint32_t a = bits & 0x7fffffffu;
    return std::min((a - 0x38000000u + 4095u + ((a >> 13) & 1u)) >> 13, 31744u);
}

static uint32_t reference_perm(uint32_t a, uint32_t b) {
    uint32_t out = 0;
    for (unsigned i = 0; i != 4; ++i) {
        const unsigned sel = (0x03020706u >> (8 * i)) & 255u;
        const uint32_t src = sel < 4 ? b : a;
        out |= ((src >> (8 * (sel % 4))) & 255u) << (8 * i);
    }
    return out;
}

int main() {
    // Both permutations route individual bits independently. Zero and the
    // basis vectors cover every input bit, including all discarded low bits.
    for (unsigned i = 0; i <= 64; ++i) {
        const uint32_t a = i < 32 ? 1u << i : 0;
        const uint32_t b = i >= 32 && i < 64 ? 1u << (i - 32) : 0;
        if (reference_perm(a,b) != ((a >> 16) | (b & 0xffff0000u))) return 1;
    }
    uint32_t bits = 0;
    do {
        if (previous(bits) != candidate(bits)) {
            std::cerr << "normal rounding mismatch at " << bits << '\n';
            return 1;
        }
    } while (++bits);
    std::cout << "Matched all 4294967296 normal-arm inputs and 65 permutation tests\n";
}
