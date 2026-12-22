"""Compare DXC dumpbin bodies, allowing only CSE of exact i32 products."""
import argparse
from pathlib import Path
import re

VALUE = re.compile(r'%(\d+)\b')
PRODUCT = re.compile(r'%(\d+) = mul i32 %(\d+), %(\d+)$')


def normalize(text):
    body = text.split('define void @main() {', 1)[1].split('\n}', 1)[0]
    products, names, blocks = {}, {}, {'0': []}
    block = '0'
    for line in body.splitlines():
        label = re.match(r'; <label>:(\d+)', line.strip())
        if label:
            block = label[1]
            blocks[block] = []
            continue
        code = line.split(';', 1)[0].strip()
        if not code:
            continue
        mul = PRODUCT.fullmatch(code)
        if mul:
            products[mul[1]] = (mul[2], mul[3])
        else:
            blocks[block].append(code)

    # Contract single-predecessor forwarding blocks after expanding products.
    # A phi edge must name the predecessor, a branch must name the successor.
    edges = {k: re.findall(r'label %(\d+)', rows[-1]) for k, rows in blocks.items()}
    pred = {k: [] for k in blocks}
    for k, targets in edges.items():
        for t in targets:
            pred[t].append(k)
    jump = {k for k, rows in blocks.items() if len(rows) == 1 and
            rows[0].startswith('br label ') and len(pred[k]) == 1}

    def bypass(key, mapping):
        seen = set()
        while key in jump:
            if key in seen:
                raise ValueError('Forwarding cycle')
            seen.add(key)
            key = mapping[key][0]
        return key

    order, pending = [], ['0']
    while pending:
        key = bypass(pending.pop(), edges)
        if key in names:
            continue
        names[key] = f'b{len(order)}'
        order.append(key)
        pending.extend(reversed(edges[key]))
    if len(order) + len(jump) != len(blocks):
        raise ValueError('Unreachable blocks')
    for key in order:
        for i, row in enumerate(blocks[key]):
            match = re.match(r'%(\d+) = ', row)
            if match:
                names[match[1]] = f'{names[key]}.v{i}'

    def resolve(key, phi):
        if key in jump:
            return names[bypass(key, pred if phi else edges)]
        if key not in names:
            a, b = sorted(resolve(arg, False) for arg in products[key])
            names[key] = f'mul({a},{b})'
        return names[key]

    rows = []
    for key in order:
        rows.append(names[key])
        for code in blocks[key]:
            phi = ' = phi ' in code
            row = VALUE.sub(lambda match: resolve(match[1], phi), code)
            if phi:
                prefix, pairs = row.split('[', 1)
                if not pairs.endswith(']'):
                    raise ValueError('Unsupported phi')
                row = prefix + '[' + '], ['.join(sorted(pairs[:-1].split('], ['))) + ']'
            rows.append(row)
    return rows, len(products)


def compare(original, variant):
    left, old = normalize(original)
    right, new = normalize(variant)
    if not left or left != right or new >= old:
        raise ValueError('Expected identical expanded bodies with fewer register products')
    print(f'{len(left)} matched rows after expanding register products, {old} -> {new} products')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('original', type=Path)
    parser.add_argument('variant', type=Path)
    args = parser.parse_args()
    compare(args.original.read_text(), args.variant.read_text())
