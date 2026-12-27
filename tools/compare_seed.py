"""One-off check that the seed data survived the move from `mock_backend.rs`
to `mock_backend/seed.rs`: for every seed block the multiset of string and
number literals must be the same in both versions. Kept in tools/, not
part of the project.

    git show HEAD:src/mock_backend.rs > tools/old-mock.rs
    python tools/compare_seed.py
"""
import io
import re
import sys
from collections import Counter

OLD = io.open('tools/old-mock.rs', encoding='utf-8').read()
NEW = io.open('src/mock_backend/seed.rs', encoding='utf-8').read()

LITERAL = re.compile(r'"(?:[^"\\]|\\.)*"|0x[0-9a-fA-F]+|\b\d[\d_]*\b')


def between(text, start, end):
    """The source from the line that starts with `start` up to the line that
    starts with `end`, indentation ignored."""
    lines = text.splitlines()
    stripped = [line.strip() for line in lines]
    first = next(n for n, line in enumerate(stripped) if line.startswith(start))
    last = next(n for n, line in enumerate(stripped) if n > first and line.startswith(end))
    return '\n'.join(lines[first:last])


def literals(source):
    """String and number literals as a multiset, comment lines dropped, with
    the one constant the new version names instead of spelling out put back."""
    source = source.replace('LOUNGE_MEMBERS', '&["lena", "timur", "olga", "katya"]')
    # Only whole comment lines: strings hold URLs with `//` in them.
    source = re.sub(r'(?m)^\s*//[^\n]*', '', source)
    return Counter(token.replace('_', '') for token in LITERAL.findall(source))


def check(title, old_source, new_source):
    (a, b) = (literals(old_source), literals(new_source))
    lost, gained = a - b, b - a
    ok = not lost and not gained
    print(f'{title}: {"same literals" if ok else "DIFFERENT"} ({sum(a.values())} literals)')
    for token, times in lost.items():
        print(f'   only in the old, x{times}: {token[:100]}')
    for token, times in gained.items():
        print(f'   only in the new, x{times}: {token[:100]}')
    return ok


checks = [
    check(
        'members, workspaces and where Pavel resumes',
        between(OLD, 'const MAIN', 'fn present_chat'),
        between(NEW, 'pub(super) const MAIN', 'pub(super) fn chats()')
        + '\n' + between(NEW, 'pub(super) fn last_opened', 'pub(super) fn history'),
    ),
    check(
        'history',
        between(OLD, 'fn seed_history(s: &mut Seeder) {', 'fn is_email'),
        between(NEW, 'pub(super) fn history(now: Timestamp) -> Vec<Message> {', 'fn workspace'),
    ),
]
sys.exit(0 if all(checks) else 1)
