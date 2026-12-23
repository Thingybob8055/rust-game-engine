#!/usr/bin/env python3
"""Decides whether a PNG screenshot shows something the engine drew, and whether that is the triangle.

It uses only the standard library, so CI installs no image packages on any runner.
"""

import argparse
import struct
import sys
import zlib
from collections import Counter
from pathlib import Path

# A clear colour such as #0d121f is dark, so "black" has to be narrow.
TOLERANCE = 6
FLAT = 0.999

# The triangle's corners are red, green and blue. Tone mapping and the display's colour profile shift
# the exact shades, so a pixel counts for a corner when that channel leads both others by this much.
LEAD = 40
# Each corner's colour covers about 0.2% of a 16:9 window, and more of a squarer one.
SMALLEST_CORNER = 0.0005


def read_png(path):
    """Returns (width, height, rows), where each row is a list of (r, g, b) tuples."""
    data = Path(path).read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is not a PNG")
    position, compressed = 8, b""
    width = height = channels = 0
    while position < len(data):
        length, kind = struct.unpack(">I4s", data[position : position + 8])
        body = data[position + 8 : position + 8 + length]
        position += 12 + length
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            channels = {2: 3, 6: 4}.get(colour, 0)
            if depth != 8 or not channels or interlace:
                raise ValueError(f"{path}: only 8-bit RGB and RGBA without interlacing are supported")
        elif kind == b"IDAT":
            compressed += body

    raw = zlib.decompress(compressed)
    stride = width * channels
    previous, rows = bytearray(stride), []
    for y in range(height):
        start = y * (stride + 1)
        method, line = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride) if method else ():
            left = line[i - channels] if i >= channels else 0
            up = previous[i]
            if method == 1:
                predicted = left
            elif method == 2:
                predicted = up
            elif method == 3:
                predicted = (left + up) // 2
            else:
                corner = previous[i - channels] if i >= channels else 0
                estimate = left + up - corner
                predicted = min(
                    (left, up, corner), key=lambda candidate: abs(estimate - candidate)
                )
            line[i] = (line[i] + predicted) & 0xFF
        rows.append(list(zip(line[0::channels], line[1::channels], line[2::channels])))
        previous = line
    return width, height, rows


def write_png(path, width, height, rgb):
    def chunk(kind, body):
        checksum = zlib.crc32(kind + body)
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", checksum)

    stride = width * 3
    rows = b"".join(b"\0" + rgb[y * stride : (y + 1) * stride] for y in range(height))
    Path(path).write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows))
        + chunk(b"IEND", b"")
    )


def parse_colour(text):
    return tuple(bytes.fromhex(text.removeprefix("#")))


def triangle_problem(rows):
    """Returns None if red is above green and blue, with green on the left and blue on the right."""
    corners = {"red": [], "green": [], "blue": []}
    for y, row in enumerate(rows):
        for x, pixel in enumerate(row):
            _, middle, high = sorted(pixel)
            if high - middle >= LEAD:
                corners[("red", "green", "blue")[pixel.index(high)]].append((x, y))
    needed = SMALLEST_CORNER * len(rows) * len(rows[0])
    missing = [name for name, found in corners.items() if len(found) < needed]
    if missing:
        return f"the triangle is not visible, it has no {' or '.join(missing)} corner"
    (red_x, red_y), (green_x, green_y), (blue_x, blue_y) = (
        [sum(axis) / len(found) for axis in zip(*found)] for found in corners.values()
    )
    if not (red_y < min(green_y, blue_y) and green_x < red_x < blue_x):
        return "there is red, green and blue, but not where the triangle's corners belong"
    return None


def describe(path, backdrop=None, triangle=False):
    """Returns (problem or None, summary) for the middle 80% of the image, which leaves out title bars."""
    width, height, rows = read_png(path)
    rows = [row[width // 10 : width - width // 10] for row in rows[height // 10 : height - height // 10]]
    counts = Counter()
    for row in rows:
        counts.update(row)
    total = sum(counts.values())
    if not total:
        return "the image is empty", f"{width}x{height}"
    top = ", ".join(f"#{r:02x}{g:02x}{b:02x} {n / total:.1%}" for (r, g, b), n in counts.most_common(4))
    summary = f"{width}x{height}, {len(counts)} colours in the middle: {top}"

    blank = {"black": (0, 0, 0), "white": (255, 255, 255)}
    if backdrop:
        blank["the backdrop behind it"] = backdrop
    for name, colour in blank.items():
        near = sum(
            n for pixel, n in counts.items() if max(abs(a - b) for a, b in zip(pixel, colour)) <= TOLERANCE
        )
        if near / total >= FLAT:
            return f"it shows only {name}", summary
    return triangle_problem(rows) if triangle else None, summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image")
    parser.add_argument("--backdrop", type=parse_colour, help="colour behind the canvas, as RRGGBB")
    arguments = parser.parse_args()
    problem, summary = describe(arguments.image, arguments.backdrop)
    print(f"{arguments.image}: {summary}")
    if problem:
        sys.exit(f"{arguments.image}: nothing was drawn, {problem}")


if __name__ == "__main__":
    main()
