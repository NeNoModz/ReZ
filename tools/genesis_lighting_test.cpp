// Model the two slice_lit control flows. A payload bit means a nonzero word.
#include <cstdint>
#include <iostream>

struct Result { bool lit; unsigned reads; };

Result original(unsigned header, unsigned payload) {
    unsigned reads = 1;
    if (!header) return {false, reads};
    for (unsigned i = 0; i < 12; ++i) {
        if (!(header & (1u << i))) return {true, reads};
        ++reads;
        if (!(payload & (1u << i))) return {true, reads};
    }
    if (!(header & 4096)) return {false, reads};
    return {bool(payload & 4096), reads + 1};
}

Result candidate(unsigned header, unsigned payload) {
    if ((header & 4095) != 4095) return {header != 0, 1};
    unsigned reads = 1;
    for (unsigned i = 0; i < 12; ++i) {
        ++reads;
        if (!(payload & (1u << i))) return {true, reads};
    }
    if (!(header & 4096)) return {false, reads};
    return {bool(payload & 4096), reads + 1};
}

struct Stats {
    std::uint64_t cases = 0, before = 0, after = 0, improved = 0;
    void add(Result a, Result b) {
        ++cases;
        before += a.reads;
        after += b.reads;
        improved += a.reads > b.reads;
    }
    void print(const char* name) const {
        std::cout << name << ',' << cases << ',' << before << ',' << after << ',' << improved << '\n';
    }
};

int main() {
    Stats all, empty, dense, full_payload, missing;
    // High bits only affect zero detection. Represent the extra class by bit 31.
    for (unsigned n = 0; n <= 8192; ++n) {
        unsigned h = n == 8192 ? 0x80000000u : n;
        for (unsigned p = 0; p < 8192; ++p) {
            Result a = original(h, p), b = candidate(h, p);
            if (a.lit != b.lit || a.reads < b.reads) {
                std::cerr << "Mismatch " << h << " " << p << '\n';
                return 1;
            }
            all.add(a,b);
            if (!h) empty.add(a,b);
            else if ((h & 4095) == 4095) dense.add(a,b);
            else missing.add(a,b);
            if (p == 8191) full_payload.add(a,b);
        }
    }
    std::cout << "distribution,cases,original_reads,candidate_reads,fewer_reads\n";
    all.print("uniform_classes");
    empty.print("zero_header");
    dense.print("full_low_mask");
    missing.print("nonzero_incomplete");
    full_payload.print("all_payload_nonzero");
}
