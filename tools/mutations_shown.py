"""Breaks the core in one place, runs the test that must go red, and puts the code back."""

import subprocess
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[2]
SCREEN = ROOT / "client/core/src/screen.rs"

BREAKS = [
    (
        "what follows a message that went is looked at again",
        "what_follows_a_message_that_went_is_looked_at_again",
        (
            "            messages.remove(at);\n"
            "            // What follows may now be folded into another one.\n"
            "            changed.extend(messages.get(at).map(|next| next.id.clone()));\n"
        ),
        "            messages.remove(at);\n",
    ),
    (
        "only the rows that came out different are told of",
        "only_the_rows_that_came_out_different_are_told_of",
        "            if row != *was {\n",
        "            if true {\n",
    ),
]


def run(name):
    built = subprocess.run(
        ["cargo", "test", "-p", "spider-core", "--test", "engine", name],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return built.returncode, built.stdout + built.stderr


def main():
    original = SCREEN.read_bytes()
    for what, name, old, new in BREAKS:
        text = original.decode("utf-8")
        assert text.count(old) == 1, (what, text.count(old))
        SCREEN.write_bytes(text.replace(old, new).encode("utf-8"))
        try:
            code, out = run(name)
        finally:
            SCREEN.write_bytes(original)
        verdict = "RED" if code != 0 else "GREEN"
        print(f"broken {what}: the test is {verdict}")
        if code == 0:
            sys.exit(1)
    code, _ = run("shown::")
    print("code put back: shown tests are", "GREEN" if code == 0 else "RED")
    if code != 0:
        sys.exit(1)


main()
