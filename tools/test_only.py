"""What of the working code is called only from tests and tools.

For every public function, type, constant and module declared under the source
folders, counts the references outside its own declaration, in the working code
and in the tests and tools apart. Struct fields are not looked at: a name of a
field is the same all over the code.
"""

import re
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[2]

# (name, folders of the working code, folders of tests and tools)
PARTS = [
    ("server", ["server/src"], ["server/tests", "client/core/tests", "client/examples"]),
    ("client/core", ["client/core/src"], ["client/core/tests", "client/examples"]),
    ("client", ["client/src"], ["client/examples", "client/core/tests"]),
]

FUNCTION = re.compile(r"^\s*pub(?:\([a-z]+\))?\s+(?:async\s+)?(?:const\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)")
ITEM = re.compile(
    r"^\s*pub(?:\([a-z]+\))?\s+(?:struct|enum|trait|type|mod|use)\s+([A-Za-z_][A-Za-z0-9_]*)"
    r"|^\s*pub(?:\([a-z]+\))?\s+(?:const|static)\s+([A-Za-z_][A-Za-z0-9_]*)\s*:"
)
REEXPORT = re.compile(r"^\s*pub\s+use\s+(.*);")


def cut_tests(text: str) -> str:
    """The working code: what comes after the first `#[cfg(test)]` is unit tests."""
    cut = text.find("#[cfg(test)]")
    return text if cut == -1 else text[:cut]


def read(folder: Path):
    for path in sorted(folder.rglob("*.rs")):
        yield path, path.read_text(encoding="utf-8", errors="replace")


def main():
    for name, working, testing in PARTS:
        working_files = [(path, cut_tests(text)) for folder in working for path, text in read(ROOT / folder)]
        testing_files = [(path, text) for folder in testing for path, text in read(ROOT / folder)]
        # The unit tests of the working code count as tests.
        for folder in working:
            for path, text in read(ROOT / folder):
                cut = text.find("#[cfg(test)]")
                if cut != -1:
                    testing_files.append((path, text[cut:]))

        rows = []
        for path, text in working_files:
            relative = path.relative_to(ROOT).as_posix()
            lines = text.splitlines()
            for number, line in enumerate(lines, start=1):
                reexport = REEXPORT.match(line)
                if reexport:
                    for item in re.findall(r"[{,]\s*([A-Za-z_][A-Za-z0-9_]*)", "{" + reexport.group(1) + ","):
                        rows.append((relative, number, item, "re-export"))
                    continue
                found = FUNCTION.match(line) or ITEM.match(line)
                if found:
                    rows.append((relative, number, found.group(1) or found.group(2), "item"))

        only_tests, both, nobody = [], [], []
        for relative, number, item, kind in rows:
            if item in {"crate", "self", "super"}:
                continue
            word = re.compile(r"(?<![A-Za-z0-9_])" + re.escape(item) + r"(?![A-Za-z0-9_])")
            in_working = 0
            for other, other_text in working_files:
                for at, other_line in enumerate(other_text.splitlines(), start=1):
                    if other == ROOT / relative and at == number:
                        continue
                    if word.search(other_line):
                        in_working += 1
            in_tests = sum(len(word.findall(other_text)) for _, other_text in testing_files)
            row = f"  {relative}:{number}  {item}  ({kind}; working {in_working}, tests {in_tests})"
            if in_working == 0:
                (only_tests if in_tests else nobody).append(row)
            elif in_tests:
                both.append(row)

        print(f"== {name}: {len(rows)} public names")
        print("  -- called from tests and tools only:")
        print("\n".join(only_tests) or "    none")
        print("  -- called from nowhere:")
        print("\n".join(nobody) or "    none")
        print("  -- called from both (functions only):")
        print("\n".join(row for row in both if "(item; working" in row and "  mod " not in row and "struct" not in row and "use " not in row) or "    none")


main()
