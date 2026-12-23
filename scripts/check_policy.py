#!/usr/bin/env python3
"""Fails if a rule from docs/architecture.md is broken:

1. `bevy_pbr`, or a WebGL feature of Bevy or wgpu, is in the dependency graph of any target.
2. Platform-specific `cfg` is used outside `engine_platform` and the app shells.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

TARGETS = [
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "wasm32-unknown-unknown",
    "aarch64-apple-ios",
    "aarch64-apple-ios-sim",
    "aarch64-linux-android",
    "x86_64-linux-android",
    # Cargo's union of every target, which also covers any that is not listed above.
    "all",
]

# Bevy's `webgl2` feature turns on `webgl` in its own crates and in wgpu.
BANNED_FEATURE = re.compile(r"^(?:bevy|wgpu)\w*(?:-\w+)* feature \"webgl\w*\"")
BANNED_CRATE = re.compile(r"^bevy_pbr\b")

# The gallery is the shared library plus the desktop and web shell, so only its `main.rs` is a shell.
# Cargo has one manifest for both, so that may name what the shell needs.
CFG_ALLOWED = re.compile(
    r"^(?:crates/engine_platform/|third_party/|apps/(?!gallery/)|apps/gallery/(?:src/main\.rs|Cargo\.toml)$)"
)
CFG_START = re.compile(r"\bcfg(?:_attr)?\s*!?\s*\(")
PLATFORM_PREDICATE = re.compile(r"\btarget_\w+|\bunix\b|\bwindows\b")
STRING_LITERAL = re.compile(r'"(?:\\.|[^"\\])*"')
TOML_TARGET_TABLE = re.compile(r"^[ \t]*\[+[ \t]*target[ \t]*\.", re.MULTILINE)
BUILD_SCRIPT_TARGET = re.compile(r"\bCARGO_CFG_(?:TARGET_\w+|UNIX|WINDOWS)\b")


def run(*command):
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    if result.returncode != 0:
        sys.exit(f"`{' '.join(command)}` failed:\n{result.stderr}")
    return result.stdout


def dependency_problems(target):
    tree = run(
        "cargo", "tree", "--locked", "--workspace", "--all-features", "--target", target,
        "--edges", "normal,build,dev,features", "--prefix", "none",
    )
    lines = set(tree.splitlines())
    if not any(line.startswith("bevy_render v") for line in lines):
        sys.exit(f"{target}: bevy_render is not in the graph, so this check is not reading it correctly")
    return sorted(
        f"{target}: {line}" for line in lines if BANNED_CRATE.match(line) or BANNED_FEATURE.match(line)
    )


def predicate_at(text, start):
    """Returns the text between the parenthesis that opens at `start - 1` and its partner."""
    depth = 1
    for end in range(start, len(text)):
        if text[end] == "(":
            depth += 1
        elif text[end] == ")":
            depth -= 1
            if depth == 0:
                return text[start:end]
    return text[start:]


def blank_comment_lines(text, marker):
    return "\n".join("" if line.lstrip().startswith(marker) else line for line in text.split("\n"))


def cfg_problems(path):
    is_toml = path.endswith(".toml")
    text = blank_comment_lines((ROOT / path).read_text(encoding="utf-8"), "#" if is_toml else "//")
    if is_toml:
        offsets = [match.start() for match in TOML_TARGET_TABLE.finditer(text)]
    else:
        offsets = [match.start() for match in BUILD_SCRIPT_TARGET.finditer(text)]
        for match in CFG_START.finditer(text):
            predicate = STRING_LITERAL.sub('""', predicate_at(text, match.end()))
            if PLATFORM_PREDICATE.search(predicate):
                offsets.append(match.start())
    for offset in sorted(offsets):
        number = text.count("\n", 0, offset) + 1
        yield f"{path}:{number}: {text.splitlines()[number - 1].strip()}"


def main():
    problems = []
    for target in TARGETS:
        problems += dependency_problems(target)
    print(f"Checked the dependency graph of {len(TARGETS)} targets.")

    # Untracked files are included so that the check also works before a commit.
    listed = run("git", "ls-files", "--cached", "--others", "--exclude-standard", "*.rs", "*Cargo.toml")
    files = [path for path in listed.splitlines() if (ROOT / path).is_file()]
    if not files:
        sys.exit("No source files found, so the cfg check is not reading the repository correctly")
    restricted = [path for path in files if not CFG_ALLOWED.match(path)]
    for path in restricted:
        problems += cfg_problems(path)
    print(f"Checked {len(restricted)} of {len(files)} files for platform-specific cfg.")

    if problems:
        print("\nNot allowed by docs/architecture.md:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        print(
            "\nMove platform code to crates/engine_platform or an app shell. "
            "Use `cargo tree -i <crate> --target <target>` to see what pulls in a crate.",
            file=sys.stderr,
        )
        return 1
    print("No problems found.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
