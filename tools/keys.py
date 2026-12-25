#!/usr/bin/env python3
"""Looks at the keys in a screenshot of a calculator mode (a binary PPM, no toast or drawer open).

    keys.py SHOT.ppm

Prints "KEYS SHORT CUT": the keys found under the display, how many are shorter than a line of label text, and how
many have something drawn right at an edge, where a label too big for its key is cut off.
"""
import sys
from collections import Counter

LABEL_LINE = 21  # body text


def read(path):
    with open(path, "rb") as f:
        data = f.read()
    magic, w, h, _max, pixels = data.split(maxsplit=4)
    assert magic == b"P6"
    return int(w), int(h), pixels


def far(a, b, by):
    return abs(a[0] - b[0]) + abs(a[1] - b[1]) + abs(a[2] - b[2]) > by


def blocks(w, h, px, ground):
    """The bounding boxes of the connected areas that are not the window's background."""
    on = bytearray(w * h)
    for i in range(w * h):
        on[i] = far(px[3 * i : 3 * i + 3], ground, 8)
    found = []
    for start in range(w * h):
        if not on[start]:
            continue
        on[start] = 0
        stack = [start]
        x0 = x1 = start % w
        y0 = y1 = start // w
        while stack:
            i = stack.pop()
            y, x = divmod(i, w)
            x0, x1, y0, y1 = min(x0, x), max(x1, x), min(y0, y), max(y1, y)
            for j, ok in ((i - 1, x > 0), (i + 1, x < w - 1), (i - w, y > 0), (i + w, y < h - 1)):
                if ok and on[j]:
                    on[j] = 0
                    stack.append(j)
        found.append((x0, y0, x1 + 1, y1 + 1))
    return found


def cut(w, px, box):
    """Whether anything but the key's own fill is 1 or 2 pixels inside the middle of one of its edges."""
    x0, y0, x1, y1 = box
    at = lambda x, y: px[3 * (y * w + x) : 3 * (y * w + x) + 3]
    fill = Counter(at(x, y) for y in range(y0, y1) for x in range(x0, x1)).most_common(1)[0][0]
    mx, my = (x1 - x0) // 4, (y1 - y0) // 4
    ring = [(x, y) for x in range(x0 + mx, x1 - mx) for y in (y0 + 1, y0 + 2, y1 - 3, y1 - 2)]
    ring += [(x, y) for y in range(y0 + my, y1 - my) for x in (x0 + 1, x0 + 2, x1 - 3, x1 - 2)]
    return any(far(at(x, y), fill, 40) for x, y in ring if x0 <= x < x1 and y0 <= y < y1)


def main():
    w, h, px = read(sys.argv[1])
    ground = px[3 * ((h - 4) * w + 4) : 3 * ((h - 4) * w + 4) + 3]
    # Inside the window's own 1 pixel border.
    inner = b"".join(px[3 * (y * w + 2) : 3 * (y * w + w - 2)] for y in range(2, h - 2))
    w, h, px = w - 4, h - 4, inner
    found = blocks(w, h, px, ground)
    cards = [b for b in found if b[2] - b[0] >= 250 and b[3] - b[1] >= 50]
    if not cards:
        sys.exit("no display card found")
    left = min(b[0] for b in cards)
    under = [b for b in cards if b[0] < left + 40]
    top = max(b[3] for b in under)
    right = min([b[0] for b in cards if b[0] >= max(c[2] for c in under)], default=w)
    keys = [b for b in found if b[1] >= top and b[2] <= right and b[2] - b[0] >= 6 and b[3] - b[1] >= 4]
    short = sum(b[3] - b[1] < LABEL_LINE for b in keys)
    print(len(keys), short, sum(cut(w, px, b) for b in keys))


main()
