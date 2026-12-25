#!/usr/bin/env python3
"""overlap.py WITHOUT.ppm WITH.ppm X0,Y0,X1,Y1...

Prints two numbers: how many pixels differ inside the rectangles, and how many differ at all. With a shot of a
window without its toast and one with it, the first is how much the toast covers of what the rectangles hold.
"""

import sys


def ppm(path):
    with open(path, "rb") as f:
        assert f.readline().strip() == b"P6", path
        width, height = map(int, f.readline().split())
        f.readline()
        return width, height, f.read()


def main():
    width, height, a = ppm(sys.argv[1])
    other_w, other_h, b = ppm(sys.argv[2])
    assert (width, height) == (other_w, other_h) and len(a) == len(b) == width * height * 3
    changed = [a[i : i + 3] != b[i : i + 3] for i in range(0, len(a), 3)]
    inside = 0
    for rect in sys.argv[3:]:
        x0, y0, x1, y1 = map(int, rect.split(","))
        assert 0 <= x0 < x1 <= width and 0 <= y0 < y1 <= height, rect
        inside += sum(sum(changed[y * width + x0 : y * width + x1]) for y in range(y0, y1))
    print(inside, sum(changed))


main()
