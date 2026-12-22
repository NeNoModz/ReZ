"""Shorten the integer half conversion in ray candidate opacity tests."""
import re


def compact(text):
    lines = text.splitlines(keepends=True)
    count = 0
    for i, line in enumerate(lines):
        if '32256u' not in line or not line.startswith('        uint b') or not line.endswith('65535u;\n'):
            continue
        k = next(j for j in range(i - 6, i - 12, -1) if lines[j].endswith(' >> 23u;\n'))
        exp, distance, shift, mant, q, last = [
            re.fullmatch(r'        uint (b\d+) = .*;\n', row)[1] for row in lines[k:k+6]]
        a = re.fullmatch(r'        uint b\d+ = (b\d+) >> 23u;\n', lines[k])[1]
        old = f'({q} + ((({mant} >> {last}) & 1u) & (uint(({mant} & ((1u << {last}) - 1u)) != 0u) | ({q} & 1u))))'
        expected = [
            f'{distance} = 126u - {exp}', f'{shift} = ({distance} > 31u) ? 31u : {distance}',
            f'{mant} = ({exp} == 0u) ? 0u : (({a} & 8388607u) | 8388608u)',
            f'{q} = {mant} >> {shift}', f'{last} = {shift} - 1u']
        if (lines[k+1:k+6] != [f'        uint {s};\n' for s in expected]
                or f'({a} < 947912704u) ? {old}' not in line):
            raise ValueError('Unexpected candidate rounding expression')
        # Only exponents 0..112 use this arm. Bound both shifts even on
        # speculative execution. At exponent zero a 31-bit shift rounds to zero.
        lines[k+1] = f'        uint {distance} = 125u - {exp};\n'
        lines[k+2] = f'        uint {shift} = min({distance}, 30u) + 1u;\n'
        lines[k+3] = f'        uint {mant} = ({a} & 8388607u) | 8388608u;\n'
        new = f'(({mant} + ((1u << {last}) - 1u) + ({q} & 1u)) >> {shift})'
        lines[i] = line.replace(old, new)
        count += 1
    return ''.join(lines), count
