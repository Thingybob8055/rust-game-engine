#!/usr/bin/env python3
"""Fails if a Windows program would not start on a normal PC.

It has to be a 64-bit console program that needs no Visual C++ runtime. When this runs on Windows,
every DLL it needs must also be part of Windows.
"""

import os
import re
import struct
import sys
from pathlib import Path

X64, CONSOLE = 0x8664, 3
EXTRA_RUNTIME = re.compile(r"^(?:vcruntime|msvcp|msvcr\d|concrt|vcomp|mfc|libgcc|libstdc)", re.IGNORECASE)


def read_program(data):
    """Returns (machine, subsystem, DLL names) from a PE file, including DLLs that load on first use."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[:2] != b"MZ" or data[pe : pe + 4] != b"PE\0\0":
        raise ValueError("not a Windows program")
    machine, section_count = struct.unpack_from("<HH", data, pe + 4)
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    if struct.unpack_from("<H", data, optional)[0] != 0x20B:
        raise ValueError("not a 64-bit program")
    subsystem = struct.unpack_from("<H", data, optional + 68)[0]

    sections = []
    for index in range(section_count):
        size, address, raw_size, raw = struct.unpack_from("<IIII", data, optional + optional_size + 40 * index + 8)
        sections.append((address, max(size, raw_size), raw))

    def offset(address):
        for start, size, raw in sections:
            if start <= address < start + size:
                return raw + address - start
        raise ValueError(f"address {address:#x} is in no section")

    # Each table is a list of fixed-size entries that ends with an entry of zeros.
    names = set()
    for directory, entry_size, name_field in [(1, 20, 12), (13, 32, 4)]:
        table = struct.unpack_from("<I", data, optional + 112 + 8 * directory)[0]
        if not table:
            continue
        entry = offset(table)
        while name := struct.unpack_from("<I", data, entry + name_field)[0]:
            start = offset(name)
            names.add(data[start : data.index(b"\0", start)].decode("ascii"))
            entry += entry_size
    return machine, subsystem, sorted(names, key=str.lower)


def main():
    if len(sys.argv) != 2:
        sys.exit(f"Usage: {sys.argv[0]} <program.exe>")
    machine, subsystem, names = read_program(Path(sys.argv[1]).read_bytes())
    print(f"Needs {len(names)} DLLs: {', '.join(names)}")

    problems = []
    if not names:
        problems.append("no DLLs were found, so this check is not reading the file correctly")
    if machine != X64:
        problems.append(f"it is for machine type {machine:#x}, not x64")
    if subsystem != CONSOLE:
        problems.append("it has no console window, so the log would not be visible")
    problems += [f"{name} is an extra runtime" for name in names if EXTRA_RUNTIME.match(name)]
    if sys.platform == "win32":
        system = Path(os.environ["SystemRoot"], "System32")
        problems += [
            f"{name} is not part of Windows"
            for name in names
            # Windows resolves API set names itself, and they need not exist as files.
            if not name.lower().startswith(("api-ms-win-", "ext-ms-")) and not (system / name).is_file()
        ]
    for problem in problems:
        print(f"FAILED: {problem}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
