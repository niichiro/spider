"""Prints the given lines of a file as UTF-8: the console garbles Cyrillic."""

import sys

sys.stdout.reconfigure(encoding="utf-8")

path = sys.argv[1]
for span in sys.argv[2:]:
    first, _, last = span.partition("-")
    lines = open(path, encoding="utf-8", newline="").read().split("\n")
    for number in range(int(first), int(last or first) + 1):
        print(f"{number}: {lines[number - 1].rstrip(chr(13))}")
    print()
