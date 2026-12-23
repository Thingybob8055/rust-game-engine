#!/usr/bin/env python3
"""Fails unless a phone screenshot shows the gallery's triangle in an app that fills the screen.

`screenshot.py` ignores the outer 10% of an image, because desktop windows have a title bar there. On a
phone, that is where a window of the wrong size shows, as a black strip.
"""

import sys

import screenshot

# 1% from the edge is outside the clock, the battery and the middle of the home indicator.
NEAR, FAR = 0.01, 0.99
EDGE_POINTS = [(x, y) for y in (NEAR, FAR) for x in (0.05, 0.2, 0.8, 0.95)]
EDGE_POINTS += [(x, y) for x in (NEAR, FAR) for y in (0.2, 0.4, 0.6, 0.8)]
SAME = 12


def edge_problem(width, height, rows):
    """The gallery's background is one colour, so it has to be the same along all four edges."""
    colours = {(x, y): rows[int(y * height)][int(x * width)] for x, y in EDGE_POINTS}
    for (x, y), colour in colours.items():
        for name, blank in (("black", 0), ("white", 255)):
            if all(abs(channel - blank) <= screenshot.TOLERANCE for channel in colour):
                return f"it is {name} at {x:.0%} of the width and {y:.0%} of the height"
    for channel in zip(*colours.values()):
        if max(channel) - min(channel) > SAME:
            return f"its edges have different colours: {sorted(set(colours.values()))}"
    return None


def main():
    path = sys.argv[1]
    width, height, rows = screenshot.read_png(path)
    problem = edge_problem(width, height, rows) or screenshot.triangle_problem(rows)
    if problem:
        sys.exit(f"{path}: {problem}")
    print(f"{path}: the triangle is visible and the app fills the {width}x{height} screen")


if __name__ == "__main__":
    main()
