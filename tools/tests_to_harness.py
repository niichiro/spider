"""The core's end-to-end tests stand the server up through the harness."""

import re
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[2]
TESTS = ROOT / "client/core/tests/engine"


def main():
    for path in sorted(TESTS.glob("*.rs")):
        text = path.read_bytes().decode("utf-8")
        before = text
        eol = "\r\n" if "\r\n" in text else "\n"

        text = text.replace("spider_server::start_in_background(", "spider_harness::start_in_background(")
        # What the stand gives back: the port, the App, and what can be held back.
        text = re.sub(r"\(server, app\) = (spider_harness::start_in_background)", r"(server, app, holds) = \1", text)
        text = re.sub(r"\(server, _app\) = (spider_harness::start_in_background)", r"(server, _app, _holds) = \1", text)
        text = re.sub(r"\(other, _other\) = (spider_harness::start_in_background)", r"(other, _other, _holds) = \1", text)
        # Holding is the stand's, not the App's.
        text = text.replace("signed.app.hold(", "signed.holds.hold(")
        text = text.replace("signed.app.release(", "signed.holds.release(")
        text = text.replace("    app.hold(Held::", "    holds.hold(Held::")
        text = text.replace("    app.release(Held::", "    holds.release(Held::")
        text = text.replace("use spider_server::Held;", "use spider_harness::Held;")
        text = text.replace("use spider_server::{Config, Held};", "use spider_harness::Held;" + eol + "use spider_server::Config;")

        if text != before:
            path.write_bytes(text.encode("utf-8"))
            changed = sum(1 for a, b in zip(before.splitlines(), text.splitlines()) if a != b)
            print(f"{path.relative_to(ROOT).as_posix()}: {changed} lines")


main()
