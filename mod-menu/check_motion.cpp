#include "rez_menu_motion.h"

#include <cassert>
#include <cmath>
#include <cstdio>
#include <limits>

int main() {
    using rezstyle::Motion;
    for (int hz : {30, 60, 120, 240}) {
        Motion appear;
        const float tick = 1.f / static_cast<float>(hz);
        for (int frame = 0; frame < hz; ++frame) {
            const float previous = appear.value;
            appear.update(1.f, tick, 0.18f);
            assert(appear.value >= previous && appear.value <= 1.f);
            if (frame >= static_cast<int>(std::ceil(hz * 0.18f))) assert(appear.value == 1.f);
        }
    }

    Motion focus;
    focus.update(8.f, 0.04f, 0.12f);
    const float partial = focus.value;
    assert(partial > 0.f && partial < 8.f);
    focus.update(1.f, 0.f, 0.12f);
    assert(focus.value == partial);
    focus.update(1.f, 0.04f, 0.12f);
    assert(focus.value < partial && focus.value >= 1.f);
    focus.update(1.f, 0.12f, 0.12f);
    assert(focus.value == 1.f);
    focus.update(6.f, 0.f, 0.f);
    assert(focus.value == 6.f);  // reduced motion
    focus.update(7.f, std::numeric_limits<float>::quiet_NaN(), 0.12f);
    assert(focus.value == 6.f);

    assert(rezstyle::visibleRows(11, 0.8f, 0.0365f) == 11);
    assert(rezstyle::visibleRows(11, 0.28f, 0.0365f) == 7);
    assert(rezstyle::visibleRows(11, -0.25f, 0.0365f) == 1);
    assert(rezstyle::visibleRows(11, 0.25f, 0.f) == 11);
    std::puts("Menu motion, reduced motion and responsive row counts passed.");
}
