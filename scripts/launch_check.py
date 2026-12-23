#!/usr/bin/env python3
"""Starts a desktop build, watches it for 10 seconds and takes a screenshot of its window.

Fails if the program exits early, logs a panic, a GPU error or any other error, never reports
a GPU, or shows a window with nothing in it. With `--triangle`, the window has to show the
gallery's triangle.

Linux needs `xdotool` and ImageMagick, and an X server such as Xvfb. Windows and macOS need nothing.
"""

import argparse
import os
import re
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import screenshot

START_TIMEOUT = 60
WATCH_SECONDS = 10

GPU = re.compile(r"AdapterInfo \{.*")
BAD_LINE = re.compile(
    r"panicked at|Caught rendering error|DeviceLost|Validation Error|VUID-|(?:^|\s)ERROR\s"
)

MACOS_WINDOW_ID = """
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for window in windows where window[kCGWindowOwnerPID as String] as? Int == pid
    && window[kCGWindowLayer as String] as? Int == 0 {
    print(window[kCGWindowNumber as String] as! Int)
    break
}
"""


def run(*command, timeout=60):
    result = subprocess.run(command, capture_output=True, text=True, timeout=timeout)
    if result.returncode != 0:
        raise RuntimeError(f"`{command[0]}` failed: {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout.strip()


def capture_linux(pid, path):
    # `xdotool search` also exits with 1 when it finds nothing, so its exit code is not an error.
    search = ["xdotool", "search", "--onlyvisible", "--pid", str(pid)]
    windows = subprocess.run(search, capture_output=True, text=True, timeout=60).stdout.split()
    if not windows:
        raise RuntimeError("the program has no visible window")
    # PNG24 leaves out the alpha channel, which has no meaning in an X window.
    run("import", "-window", windows[-1], f"PNG24:{path}")


def capture_macos(pid, path):
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder, "window_id.swift")
        source.write_text(MACOS_WINDOW_ID, encoding="utf-8")
        # The first use of Swift on a new machine is slow.
        window = run("swift", str(source), str(pid), timeout=300)
    if not window:
        raise RuntimeError("the program has no visible window")
    run("screencapture", "-x", "-o", "-l", window, str(path))


def capture_windows(pid, path):
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    gdi32 = ctypes.WinDLL("gdi32", use_last_error=True)
    # Handles are pointers, and ctypes would cut them to 32 bits without these declarations.
    handle, number = wintypes.HANDLE, ctypes.c_int
    for function, result, arguments in [
        (user32.GetWindowThreadProcessId, wintypes.DWORD, [handle, ctypes.c_void_p]),
        (user32.IsWindowVisible, wintypes.BOOL, [handle]),
        (user32.SetWindowPos, wintypes.BOOL, [handle, handle, *[number] * 4, wintypes.UINT]),
        (user32.GetClientRect, wintypes.BOOL, [handle, ctypes.c_void_p]),
        (user32.ClientToScreen, wintypes.BOOL, [handle, ctypes.c_void_p]),
        (user32.GetDC, handle, [handle]),
        (gdi32.CreateCompatibleDC, handle, [handle]),
        (gdi32.CreateCompatibleBitmap, handle, [handle, number, number]),
        (gdi32.SelectObject, handle, [handle, handle]),
        (gdi32.BitBlt, wintypes.BOOL, [handle, *[number] * 4, handle, number, number, wintypes.DWORD]),
        (
            gdi32.GetDIBits,
            number,
            [handle, handle, wintypes.UINT, wintypes.UINT, *[ctypes.c_void_p] * 2, wintypes.UINT],
        ),
    ]:
        function.restype, function.argtypes = result, arguments

    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(window):
            found.append(window)
        return True

    user32.EnumWindows(visit, 0)
    if not found:
        raise RuntimeError("the program has no visible window")
    window = found[0]

    # The capture reads the screen, so keep other windows from covering this one.
    topmost, keep_size_and_position = -1, 0x0001 | 0x0002
    user32.SetWindowPos(window, topmost, 0, 0, 0, 0, keep_size_and_position)
    time.sleep(1)

    area, corner = wintypes.RECT(), wintypes.POINT(0, 0)
    user32.GetClientRect(window, ctypes.byref(area))
    user32.ClientToScreen(window, ctypes.byref(corner))
    x, y = max(corner.x, 0), max(corner.y, 0)
    width = min(corner.x + area.right, user32.GetSystemMetrics(0)) - x
    height = min(corner.y + area.bottom, user32.GetSystemMetrics(1)) - y
    if width <= 0 or height <= 0:
        raise RuntimeError(f"the window is not on the screen: {width}x{height} at {x},{y}")

    screen = user32.GetDC(None)
    memory = gdi32.CreateCompatibleDC(screen)
    bitmap = gdi32.CreateCompatibleBitmap(screen, width, height)
    gdi32.SelectObject(memory, bitmap)
    copy_source = 0x00CC0020
    if not gdi32.BitBlt(memory, 0, 0, width, height, screen, x, y, copy_source):
        raise RuntimeError(f"the screen could not be read: {ctypes.WinError(ctypes.get_last_error())}")
    # BITMAPINFOHEADER for 32-bit BGRX. The negative height asks for the top row first.
    header = ctypes.create_string_buffer(struct.pack("<IiiHHIIiiII", 40, width, -height, 1, 32, *[0] * 6))
    pixels = ctypes.create_string_buffer(width * height * 4)
    if gdi32.GetDIBits(memory, bitmap, 0, height, pixels, header, 0) != height:
        raise RuntimeError("the captured pixels could not be read")
    rgb = bytearray(width * height * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = pixels.raw[2::4], pixels.raw[1::4], pixels.raw[0::4]
    screenshot.write_png(path, width, height, bytes(rgb))


CAPTURE = {"linux": capture_linux, "darwin": capture_macos, "win32": capture_windows}


def watch(process, log_path, screenshot_path, triangle):
    """Yields each problem found while the program runs."""

    def exited():
        return f"the program exited early with code {process.returncode}"

    started = time.monotonic()
    while not GPU.search(log_path.read_text(encoding="utf-8", errors="replace")):
        if process.poll() is not None:
            yield exited()
            return
        if time.monotonic() - started > START_TIMEOUT:
            yield f"no `AdapterInfo` line in the log after {START_TIMEOUT} seconds, so no GPU was opened"
            return
        time.sleep(0.2)

    try:
        process.wait(timeout=WATCH_SECONDS)
        yield exited()
        return
    except subprocess.TimeoutExpired:
        pass

    try:
        CAPTURE[sys.platform](process.pid, screenshot_path)
        problem, summary = screenshot.describe(screenshot_path, triangle=triangle)
        print(f"Screenshot: {summary}")
        if problem:
            yield f"wrong picture in the window: {problem}"
    except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        yield f"no usable screenshot: {error}"

    if process.poll() is not None:
        yield exited()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("--output", type=Path, required=True, help="folder for gallery.log and gallery.png")
    parser.add_argument("--triangle", action="store_true", help="fail unless the triangle is visible")
    arguments = parser.parse_args()
    program = arguments.program.resolve(strict=True)
    output = arguments.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    log_path, screenshot_path = output / "gallery.log", output / "gallery.png"
    screenshot_path.unlink(missing_ok=True)

    with open(log_path, "wb") as log:
        process = subprocess.Popen(
            [program],
            cwd=program.parent,
            stdout=log,
            stderr=subprocess.STDOUT,
            env={**os.environ, "NO_COLOR": "1", "RUST_BACKTRACE": "1"},
        )
        try:
            problems = list(watch(process, log_path, screenshot_path, arguments.triangle))
        finally:
            process.kill()
            process.wait()

    text = log_path.read_text(encoding="utf-8", errors="replace")
    print(f"--- {log_path.name}\n{text}---")
    gpu = GPU.search(text)
    print(f"GPU: {gpu.group() if gpu else 'none reported'}")
    problems += [f"bad log line: {line}" for line in text.splitlines() if BAD_LINE.search(line)]
    for problem in problems:
        print(f"FAILED: {problem}", file=sys.stderr)
    if not problems:
        print(f"Ran for {WATCH_SECONDS} seconds after opening the GPU, with no errors in the log.")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
