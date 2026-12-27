#!/usr/bin/env python3
"""The no-orphans check (Brain v3, step one): every topic has a reader in
another program, and every service a caller.

Reads the product's Rust code under os/crates (never tests, benches or
examples, nor `#[cfg(test)]` items), finds every bus call, works out the
topic or service name it uses, and lists for each name who publishes or
serves it and who reads or calls it. An orphan is:

- `unread`: a topic published that no other program reads or names;
- `named-only`: a topic published (or a service served) that another
  program names in its code (a table, a list, a manifest) with no read or
  call of it seen: each needs a look;
- `unpublished`: a topic read that no program publishes;
- `uncalled`: a service served that nobody calls (a call from the same
  crate counts, as one binary may run as two units);
- `unserved`: a service called that no program serves;
- `never-kept`: a topic declared an event whose last value is looked up
  (`latest`): the bus keeps none, so the look always finds nothing.

A crate stands for its program (its Cargo package name). A crate whose every
executable is a development one in os/deploy/package-binaries.json (the
virtual lamp, the evals and benches) is listed but never counts: it is not
on a lamp. The bus crate's own names (an action's `*/goal`) are the
transport's, and left out.

How a name is found, in order: a string; a `format!` (its gaps as `*`); a
constant, `Type::TOPIC`, `Type::TOPICS[i]`, through `use … as` and across
crates; a table constant; a `let`; a `for` over a table; a closure's or a
function's parameter, from its callers in the crate. A call still unresolved
takes the names its own function names; one whose function names none takes
its crate's (the weakest reading). The report lists every unresolved call
and which reading it got. This is a reading of the source, not Rust's.

A topic in sdk-read.tsv is read by the SDK's apps: the kit offers it to
developers' programs through the bridge, which names no topic in its code.
Each row must be a topic the kit's catalogs carry
(sdk/python/src/pai/catalog.json and sdk/js/src/catalog.json), and a row
that excuses no orphan (a program reads it, or nothing publishes it) fails
the check, so the list holds only the topics apps alone read. The list read
is the tree's own (`<--root>/tools/no-orphans/sdk-read.tsv`), so a base read
by a newer script is checked against its own catalogs.

A topic in by-hand.tsv is read by a person finding a fault (`pai-bus record`,
`pai-bus tap`), the same way and with the same rule for a row. A built-in
skill's `[permissions] topics` (skills/*/skill.toml, beside the os folder)
count only for enabled skills shipped by install::PRODUCT_SKILLS. The
engine supplies clock/local internally, without a bus subscription.

    orphans.py [--root os] [--json FILE] [--markdown FILE]
    orphans.py --check BASE.json   # fail on an orphan the base's run hasn't
                                   # and awaited.tsv doesn't promise, on
                                   # a promised end that has come, or on an
                                   # sdk-read.tsv or by-hand.tsv row no
                                   # longer needed

Standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

# Bus calls: method or path -> (kind, index of the name argument).
TOPIC_CALLS = {
    "publisher": ("publish", 0),
    "publisher_declared": ("publish", 0),
    "publisher_with_cadence_clock": ("publish", 0),
    "publisher_declared_with_cadence_clock": ("publish", 0),
    "subscribe": ("read", 0),
    "subscribe_typed": ("read", 0),
    "subscribe_from": ("read", 0),
    "subscribe_from_typed": ("read", 0),
    "subscribe_from_naming": ("read", 0),
    "subscribe_passing_callers": ("read", 0),
    "subscribe_typed_passing_callers": ("read", 0),
    "latest": ("read", 0),
}
SERVICE_CALLS = {
    "Server::bind": ("serve", 1),
    "Server::bind_private": ("serve", 1),
    "Client::new": ("call", 1),
    "Client::new_private": ("call", 1),
    "Client::new_private_from": ("call", 1),
    "Client::new_private_from_naming": ("call", 1),
    "Calls::new_private_from": ("call", 1),
    "Calls::new_private_from_naming": ("call", 1),
    # pai-ipc's one pinning rule for a private caller, and its one call.
    "private_call::client": ("call", 1),
    "private_call::ask": ("call", 1),
}
# Calls whose first argument is the bus but whose name is not a bus name
# (reqwest's Client::new(), say) are dropped by the name check below.
NAME = re.compile(r"^[a-z0-9_]+(/[a-z0-9_*{}]+)+$")

TEST_PARTS = {"tests", "benches", "examples", "test-support", "sound-fixtures"}
# Who reads a topic of sdk-read.tsv, and the kit's catalogs that must carry it
# (from the repository's root).
SDK_READER = "the SDK's apps"
# Who reads a topic of by-hand.tsv.
HAND_READER = "a person finding a fault"
SDK_CATALOGS = ("sdk/python/src/pai/catalog.json", "sdk/js/src/catalog.json")
# The list each of them is in.
LISTS = {SDK_READER: "sdk-read.tsv", HAND_READER: "by-hand.tsv"}
# The bus itself: its own names (an action's `*/goal`, `*/done`) are the
# transport's, not a program's.
NOT_PROGRAMS = {"bus"}


def is_test_file(path: Path) -> bool:
    if TEST_PARTS & set(path.parts):
        return True
    name = path.name
    return name in ("tests.rs", "test.rs") or name.endswith(("_tests.rs", "_test.rs")) or name.startswith("test_")


# ── brackets, outside strings, chars and comments ───────────────────────────

# One token at a time: a string (raw or not), a char, a comment, a bracket.
# A lifetime (`'a`) matches no char, so its quote is passed over.
TOKEN = re.compile(
    r'(?<![\w])(?:b?r(#*)"[\s\S]*?"\1)'
    r'|b?"(?:\\[\s\S]|[^"\\])*"'
    r"|b?'(?:\\u\{[0-9a-fA-F]+\}|\\.|[^\\'\n])'"
    r"|//[^\n]*"
    r"|/\*[\s\S]*?\*/"
    r"|[()\[\]{}]"
)
OPENS = {"(": ")", "[": "]", "{": "}"}
_PAIRS: dict[str, dict[int, int]] = {}


def pairs(text: str) -> dict[int, int]:
    """Every bracket's partner in `text`, by offset (cached per text)."""
    found = _PAIRS.get(text)
    if found is not None:
        return found
    found, stack = {}, []
    for m in TOKEN.finditer(text):
        c = m.group(0)
        if len(c) != 1:
            continue
        if c in OPENS:
            stack.append(m.start())
        elif stack and OPENS[text[stack[-1]]] == c:
            found[stack.pop()] = m.start()
    if len(text) > 512:  # a file's, kept; a short piece's is cheap again
        _PAIRS[text] = found
    return found


def matching(text: str, open_at: int, pair: str = "{}") -> int:
    """The index of the bracket closing the one at `open_at`, skipping
    strings, chars and comments; -1 when it does not close."""
    return pairs(text).get(open_at, -1)


def strip_comments(text: str) -> str:
    """The text with every comment blanked (newlines kept, so line numbers
    stay right); strings and chars are kept as they are."""
    def blank(m: re.Match) -> str:
        s = m.group(0)
        return re.sub(r"[^\n]", " ", s) if s.startswith(("//", "/*")) else s
    return TOKEN.sub(blank, text)


TEST_ATTR = re.compile(r"#\[cfg\((test|all\(test[^\]]*\))\)\]")


def strip_tests(text: str) -> str:
    """The text with every `#[cfg(test)]` item blanked (kept as newlines,
    so line numbers stay right)."""
    out = text
    pos = 0
    partner = pairs(text)  # blanking keeps every offset, so these stay right
    while True:
        m = TEST_ATTR.search(out, pos)
        if not m:
            return out
        # The item: up to its `{ … }` or its `;`, whichever comes first.
        brace = out.find("{", m.end())
        semi = out.find(";", m.end())
        if brace < 0 and semi < 0:
            return out
        if brace < 0 or (0 <= semi < brace):
            end = semi
        else:
            end = partner.get(brace, -1)
            if end < 0:
                return out
        blank = "".join("\n" if ch == "\n" else " " for ch in out[m.start():end + 1])
        out = out[:m.start()] + blank + out[end + 1:]
        pos = m.start() + 1


def top_level_args(text: str, open_at: int) -> list[tuple[str, int]] | None:
    """The arguments of the call whose `(` is at `open_at`: each one's text
    and offset, split at top-level commas."""
    close = matching(text, open_at, "()")
    if close < 0:
        return None
    args, depth, start = [], 0, open_at + 1
    i = open_at + 1
    inner = text
    while i < close:
        c = inner[i]
        if c == '"':
            j = i + 1
            while j < close and inner[j] != '"':
                j += 2 if inner[j] == "\\" else 1
            i = j + 1
            continue
        if c == "'":
            m = re.match(r"'(\\u\{[0-9a-fA-F]+\}|\\.|[^\\'])'", inner[i:])
            i += len(m.group(0)) if m else 1
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == "," and depth == 0:
            args.append((inner[start:i].strip(), start))
            start = i + 1
        i += 1
    last = inner[start:close].strip()
    if last:
        args.append((last, start))
    return args


# ── constants ───────────────────────────────────────────────────────────────

CONST = re.compile(r"\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*&(?:'static\s+)?str\s*=\s*\"([^\"]*)\"\s*;")
CONST_ALIAS = re.compile(r"\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*&(?:'static\s+)?str\s*=\s*((?:[A-Za-z_]\w*::)*[A-Z][A-Z0-9_]*(?:\[\d+\])?)\s*;")
CONST_TABLE = re.compile(r"\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*&?(?:'static\s+)?\[[^=]*?str[^=]*?\]\s*=\s*&?\[")
CONST_ARRAY = re.compile(r"\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*\[&(?:'static\s+)?str\s*;\s*\d+\]\s*=\s*\[([^\]]*)\]\s*;")
IMPL = re.compile(r"\bimpl(?:<[^>]*>)?\s+(?:[\w:<>, ]+\s+for\s+)?([A-Z]\w*)(?:<[^>{]*>)?\s*\{")


USE = re.compile(r"\buse\s+([^;]+);", re.S)


def imports(text: str) -> dict[str, tuple[str, str]]:
    """A file's `use` items: the name it is known by here -> (the crate's
    package, as `pai-body` for `pai_body::…`, or "" for `crate::`/`super::`;
    the item's own name)."""
    out: dict[str, tuple[str, str]] = {}

    def walk(prefix: str, tree: str) -> None:
        tree = tree.strip()
        if tree.endswith("}") and "{" in tree:
            head = tree[: tree.index("{")]
            inner = tree[tree.index("{") + 1: -1]
            for part, _ in top_level_args("(" + inner + ")", 0) or []:
                walk(prefix + head, part)
            return
        path = (prefix + tree).replace(" ", "")
        alias = None
        m = re.match(r"(.+?)\s+as\s+(\w+)$", prefix + tree)
        if m:
            path, alias = m.group(1).replace(" ", ""), m.group(2)
        parts = [p for p in path.split("::") if p]
        if not parts:
            return
        first = parts[0]
        crate = "" if first in ("crate", "super", "self") else first.replace("_", "-")
        out[alias or parts[-1]] = (crate, parts[-1])

    for m in USE.finditer(text):
        walk("", m.group(1))
    return out


@dataclass
class Constants:
    # Bare name -> {(crate, owner type or ""): value(s)}
    plain: dict[str, dict[tuple[str, str, str], list[str]]] = field(default_factory=dict)

    def add(self, crate: str, owner: str, name: str, values: list[str], file: str) -> None:
        self.plain.setdefault(name, {})[(crate, owner, file)] = values

    imports: dict[str, dict[str, tuple[str, str]]] = field(default_factory=dict)

    def find(self, expr: str, crate: str, file: str = "") -> list[str] | None:
        """The value(s) of a constant expression (`NAME`, `Type::NAME`,
        `path::Type::NAME`, `Type::NAMES[i]`), or None."""
        expr = expr.strip().lstrip("&").strip()
        index = None
        m = re.fullmatch(r"(.+)\[(\d+)\]", expr)
        if m:
            expr, index = m.group(1), int(m.group(2))
        parts = [p for p in expr.split("::") if p]
        if not parts or not re.fullmatch(r"[A-Z][A-Z0-9_]*", parts[-1]):
            return None
        name = parts[-1]
        owner = parts[-2] if len(parts) >= 2 and parts[-2][:1].isupper() else ""
        here = self.imports.get(file, {})
        source = ""
        if owner and owner in here:
            source, owner = here[owner]
            source = source or crate
        elif not owner and len(parts) == 1 and name in here:
            source, name = here[name]
            source = source or crate
        found = self.plain.get(name, {})
        if source:
            # Imported: the defining crate's, when it has one.
            pinned = [v for (c, o, f), v in found.items() if o == owner and c == source]
            if len({tuple(v) for v in pinned}) == 1:
                return list(pinned[0]) if index is None else ([pinned[0][index]] if index < len(pinned[0]) else None)
        candidates = [v for (c, o, f), v in found.items() if o == owner]
        if len({tuple(v) for v in candidates}) > 1:
            # The same file's, then the same crate's (or the messages').
            same = [v for (c, o, f), v in found.items() if o == owner and f == file]
            same = same or [v for (c, o, f), v in found.items() if o == owner and c == crate]
            if owner and not same:
                same = [v for (c, o, f), v in found.items() if o == owner and c == "pai-msgs"]
            candidates = same or candidates
        values = {tuple(v) for v in candidates}
        if len(values) != 1:
            return None
        chosen = list(values.pop())
        if index is not None:
            return [chosen[index]] if index < len(chosen) and chosen[index] else None
        return [v for v in chosen if v] or None


def collect_constants(files: dict[Path, tuple[str, str]]) -> Constants:
    consts = Constants()
    for path, (crate, text) in files.items():
        consts.imports[str(path)] = imports(text)
    for path, (crate, text) in files.items():
        impls = [(m.start(), matching(text, m.end() - 1), m.group(1)) for m in IMPL.finditer(text)]

        def owner_at(at: int) -> str:
            inside = [(s, e, o) for s, e, o in impls if s < at < e]
            return max(inside)[2] if inside else ""

        for m in CONST.finditer(text):
            consts.add(crate, owner_at(m.start()), m.group(1), [m.group(2)], str(path))
        for m in CONST_ARRAY.finditer(text):
            values = re.findall(r'"([^"]*)"', m.group(2))
            if values:
                consts.add(crate, owner_at(m.start()), m.group(1), values, str(path))
    # Aliases (`const TOPIC: &str = Energy::TOPIC;`) and tables of names
    # (`const LATEST: [&str; 5] = [VoiceState::TOPIC, …]`, or of tuples),
    # once the others are in; twice, for a table of aliases.
    for _ in range(2):
        for path, (crate, text) in files.items():
            impls = [(m.start(), matching(text, m.end() - 1), m.group(1)) for m in IMPL.finditer(text)]

            def owner_at(at: int) -> str:
                inside = [(s, e, o) for s, e, o in impls if s < at < e]
                return max(inside)[2] if inside else ""

            for m in CONST_ALIAS.finditer(text):
                values = consts.find(m.group(2), crate, str(path))
                if values:
                    consts.add(crate, owner_at(m.start()), m.group(1), values, str(path))
            for m in CONST_TABLE.finditer(text):
                close = matching(text, m.end() - 1, "[]")
                if close < 0:
                    continue
                values = []
                for item, _ in top_level_args("(" + text[m.end():close] + ")", 0) or []:
                    parts = [p for p, _ in (top_level_args(item, 0) or [])] if item.startswith("(") else [item]
                    got = []
                    for part in parts:
                        lit = re.fullmatch(r'"([^"]*)"', part.strip())
                        found = [lit.group(1)] if lit else consts.find(part, crate, str(path))
                        got += [v for v in found or [] if NAME.match(v)]
                    values += got if len(parts) > 1 else (got or [""])
                if any(values):
                    consts.add(crate, owner_at(m.start()), m.group(1), values, str(path))
    return consts


# ── the calls ───────────────────────────────────────────────────────────────

@dataclass
class Use:
    kind: str  # publish, read, serve, call
    name: str  # the resolved name, a pattern with * for a format!'s gap
    crate: str
    where: str  # path:line
    via: str = ""  # for a name an unresolved call takes from its function: where it is named
    looked: bool = False  # read by `latest`: the last value kept, not a subscription


@dataclass
class Unresolved:
    kind: str
    expr: str
    crate: str
    where: str
    # Its function names no bus name either: the crate's names, wherever
    # they are named, are taken as this call's (the weakest reading).
    blind: bool = False


CALLED = re.compile(r"(?<![\w])(\.|\b)([a-z_][a-z0-9_]*)\s*(?:::<[^>]*>)?\s*\(")
FN = re.compile(r"\bfn\s+([a-z_][a-z0-9_]*)\s*(?:<[^>{]*>)?\s*\(")


@dataclass
class Context:
    """What a name's resolution may look through: the constants, and every
    file of the crate (for a helper's callers)."""
    consts: Constants
    crate_files: dict[str, list[tuple[Path, str]]]
    _calls: dict[str, dict[str, list]] = field(default_factory=dict)

    def callers(self, crate: str, name: str) -> list:
        """Every call of a function or method `name` in the crate: (path,
        text, match), the match's group 1 "." for a method call."""
        index = self._calls.get(crate)
        if index is None:
            index = {}
            for path, text in self.crate_files.get(crate, []):
                for m in CALLED.finditer(text):
                    if not text[max(0, m.start() - 3):m.start()].endswith("fn "):
                        index.setdefault(m.group(2), []).append((path, text, m))
            self._calls[crate] = index
        return index.get(name, [])

    _fns: dict[str, dict[str, list]] = field(default_factory=dict)

    def bodies(self, crate: str, name: str) -> list[tuple[str, str, int, int]]:
        """Every `fn name` in the crate with a body: (path, text, start, end)."""
        index = self._fns.get(crate)
        if index is None:
            index = {}
            for path, text in self.crate_files.get(crate, []):
                for fn, _, start, end in functions(text):
                    index.setdefault(fn, []).append((str(path), text, start, end))
            self._fns[crate] = index
        return index.get(name, [])


def returned(expr: str, crate: str, ctx: Context, place: int | None, width: int, depth: int) -> list[str] | None:
    """The names a call in `expr` (`op.descriptor()`, `who_service_of(x)?`)
    gives back, from its body in the crate: element `place` of each tuple of
    `width` in it, or, for a single value, every name its body names."""
    calls = re.findall(r"(?:\.|\b)([a-z_][a-z0-9_]*)\s*\(", expr)
    if not calls:
        return None
    out = []
    for path, text, start, end in ctx.bodies(crate, calls[-1] if place is not None else calls[0]):
        body = text[start:end]
        if place is not None:
            for m in re.finditer(r"\(", body):
                items = top_level_args(text, start + m.start())
                if items and len(items) == width:
                    out += resolve(items[place][0], crate, ctx, text, start + m.start(), path, depth + 1) or []
        else:
            for m in list(REFERENCE.finditer(body)) + list(LITERAL.finditer(body)):
                token = m.group(1)
                values = [token] if m.re is LITERAL else ctx.consts.find(token, crate, path)
                out += [v for v in values or [] if NAME.match(v)]
    return out or None


_FNS: dict[str, list[tuple[str, list[str], int, int]]] = {}


def functions(text: str) -> list[tuple[str, list[str], int, int]]:
    """Every `fn` with a body in `text`: its name, its parameters' names,
    and its body's start and end, in order (cached per text)."""
    found = _FNS.get(text)
    if found is not None:
        return found
    found = []
    for m in FN.finditer(text):
        params = top_level_args(text, m.end() - 1)
        close = matching(text, m.end() - 1, "()")
        if params is None or close < 0:
            continue
        brace = text.find("{", close)
        # A `;` before the body ends a function without one, but not the `;` of an array's length
        # (`-> [Option<Subscriber>; 3] {`).
        if brace < 0 or ";" in re.sub(r"\[[^\[\]]*\]", "", text[close:brace]):
            continue
        end = matching(text, brace)
        if end > brace:
            names = [re.split(r"\s*:", p)[0].replace("mut ", "").strip() for p, _ in params]
            found.append((m.group(1), names, brace, end))
    _FNS[text] = found
    return found


def enclosing_fn(text: str, at: int) -> tuple[str, list[str], int, int] | None:
    """The innermost `fn` around `at`: its name, its parameters' names, and
    its body's start and end."""
    best = None
    for fn in functions(text):
        if fn[2] >= at:
            break
        if at < fn[3]:
            best = fn
    return best


def loop_values(text: str, body_start: int, at: int, var: str, crate: str, ctx: Context, file: str, depth: int):
    """The values `var` takes in a `for` over a literal array (of names or of
    tuples) or a constant array, before `at` in the same body."""
    loops = [m for m in re.finditer(r"\bfor\s+(.+?)\s+in\s+", text[body_start:at])]
    for m in reversed(loops):
        pattern = m.group(1).strip().lstrip("&")
        names = [p.strip().lstrip("&") for p in pattern.strip("()").split(",")]
        if var not in names:
            continue
        place = names.index(var) if pattern.startswith("(") else None
        start = body_start + m.end()
        expr = text[start:text.find("{", start)].strip()
        expr = re.sub(r"\.(iter|into_iter|copied|cloned)\(\)", "", expr).lstrip("&").strip()
        if expr.startswith("["):
            close = matching(text, start + text[start:].index("["), "[]")
            items = top_level_args("(" + text[start + text[start:].index("[") + 1:close] + ")", 0) or []
        else:
            values = ctx.consts.find(expr, crate, file)
            return values
        out = []
        for item, _ in items:
            if place is not None:
                parts = top_level_args(item, item.find("(")) if item.startswith("(") else None
                if not parts or place >= len(parts):
                    return None
                item = parts[place][0]
            values = resolve(item, crate, ctx, text, at, file, depth + 1)
            if values is None:
                return None
            out += values
        return out
    return None


IMPL = re.compile(r"\bimpl\b\s*(?:<[^{]*?>)?\s*(?:[\w:<>, &']+\s+for\s+)?([A-Za-z_]\w*)(?:<[^{]*>)?[^{;]*\{")


def impl_type(text: str, at: int) -> str | None:
    """The type of the innermost `impl` block around `at` (`Ear` in
    `impl Ear {` or `impl Trait for Ear {`), or None outside one."""
    best = None
    for m in IMPL.finditer(text, 0, at):
        end = matching(text, m.end() - 1)
        if end > at:
            best = m.group(1)
    return best


def qualifier(text: str, at: int) -> str | None:
    """The path a call at `at` is made through: `Ear` for `Ear::new(`,
    `Client` for `service::Client::new(`; None for a plain or method call."""
    m = re.search(r"([A-Za-z_]\w*)\s*(?:::<[^>]*>)?\s*::\s*$", text[max(0, at - 120):at])
    return m.group(1) if m else None


def param_values(text: str, at: int, var: str, crate: str, ctx: Context, file: str, depth: int):
    """The values a function's parameter `var` is given by its callers in the
    same crate, when every caller's argument resolves."""
    around = enclosing_fn(text, at)
    if not around:
        return None
    name, params, body_start, _ = around
    looped = loop_values(text, body_start, at, var, crate, ctx, file, depth)
    if looped is not None:
        return looped
    # A closure's parameter: `let read = |topic| …;`, then `read(X)`.
    for c in reversed(list(re.finditer(r"\blet\s+(\w+)\s*=\s*(?:move\s+)?\|([^|]*)\|", text[body_start:at]))):
        names = [re.split(r"\s*:", p)[0].strip().lstrip("&").replace("mut ", "") for p in c.group(2).split(",")]
        if var not in names:
            continue
        k = names.index(var)
        body_end = around[3]
        out = []
        for m in re.finditer(rf"(?<![\w.]){c.group(1)}\s*\(", text[body_start:body_end]):
            args = top_level_args(text, body_start + m.end() - 1)
            if args and k < len(args):
                out += resolve(args[k][0], crate, ctx, text, body_start + m.start(), file, depth + 1) or []
        return out or None
    if var not in params:
        return None
    index = params.index(var)
    method = bool(params) and params[0].lstrip("&").replace("mut ", "").strip() in ("self", "'_ self")
    # An associated function is called through its type: `Ear::new(..)` is
    # Ear's `new`, `Client::new(..)` is the bus's, not Ear's (#11808).
    own = impl_type(text, at)
    out, seen = [], False
    for path, other, m in ctx.callers(crate, name):
        through = qualifier(other, m.start()) if m.group(1) != "." else None
        # Only an impl's own function is told by its type: a free function
        # is called through its module (`listen::newest(..)`) and counts.
        if own is not None and through is not None and through not in ("Self", own):
            continue
        if True:
            args = top_level_args(other, m.end() - 1)
            if args is None:
                continue
            k = index - (1 if method and m.group(1) == "." else 0)
            if k >= len(args) or k < 0:
                continue
            values = resolve(args[k][0], crate, ctx, other, m.start(), str(path), depth + 1)
            if values:
                # Callers that resolve; one that doesn't is its own entry
                # when it is a bus call, and otherwise left out.
                out += values
                seen = True
    return out if seen else None


def resolve(expr: str, crate: str, ctx: Context, text: str, at: int, file: str = "", depth: int = 0) -> list[str] | None:
    if depth > 3:
        return None
    consts = ctx.consts
    expr = expr.strip()
    while expr.startswith("&"):
        expr = expr[1:].strip()
    m = re.fullmatch(r'"([^"\\]*)"', expr)
    if m:
        return [m.group(1)]
    m = re.fullmatch(r'format!\(\s*"([^"]*)"\s*(,.*)?\)(\.as_str\(\))?', expr, re.S)
    if m:
        return [re.sub(r"\{[^}]*\}", "*", m.group(1))]
    expr = re.sub(r"\.(as_str|as_ref|to_owned|to_string|into)\(\)$", "", expr)
    if expr.startswith("Self::"):
        # The type whose `impl` the call is in, in this very file.
        expr = f"{impl_type(text, at) or 'Self'}::{expr.removeprefix('Self::')}"
    found = consts.find(expr, crate, file)
    if found is not None:
        return found
    if re.fullmatch(r"[a-z_][a-z0-9_]*", expr):
        # A local `let name = <expr>;` before the call in the same function.
        before = text[max(0, at - 4000):at]
        lets = list(re.finditer(rf"\blet\s+(?:mut\s+)?{expr}\s*(?::[^=]+)?=\s*([^;]+);", before))
        if lets:
            inner = lets[-1].group(1).strip()
            if inner != expr:
                found = resolve(inner, crate, ctx, text, at - len(before) + lets[-1].start(), file, depth + 1)
                return found if found is not None else returned(inner, crate, ctx, None, 1, depth)
        # `let (name, ty, writers) = op.descriptor();`
        tuples = list(re.finditer(r"\blet\s+\(([^()]*)\)\s*=\s*([^;]+);", before))
        for m in reversed(tuples):
            names = [n.strip().lstrip("&").replace("mut ", "") for n in m.group(1).split(",")]
            if expr in names:
                return returned(m.group(2), crate, ctx, names.index(expr), len(names), depth)
        return param_values(text, at, expr, crate, ctx, file, depth)
    return None


CALL = re.compile(
    r"(?:\.(" + "|".join(sorted(TOPIC_CALLS, key=len, reverse=True)) + r")"
    r"|\b((?:service::|action::)?(?:" + "|".join(sorted(SERVICE_CALLS, key=len, reverse=True)) + r")))\s*\("
)


# Crates whose mentions say nothing about who uses a name: the messages
# define every name, and the bus carries them all.
NO_MENTIONS = {"pai-msgs", "pai-bus"}
REFERENCE = re.compile(r"(?<![\w:])((?:[A-Za-z_]\w*::)*[A-Z][A-Z0-9_]*(?:\[\d+\])?)(?![\w(])")
LITERAL = re.compile(r'"([a-z0-9_]+(?:/[a-z0-9_]+)+)"')
DEFINITION = re.compile(r"\bconst\s+[A-Z][A-Z0-9_]*\s*:[^=;]*=[^;]*;", re.S)


def mentions(path: Path, crate: str, text: str, consts: Constants, skip: list[tuple[int, int]], root: Path) -> list[tuple[int, Use]]:
    """Every bus name this file's code names outside the calls already read
    (a table of topics, a loop of services, a helper's argument): kind
    `mention`, which the orphan rules weigh as below."""
    if crate in NO_MENTIONS:
        return []
    spans = skip + [(m.start(), m.end()) for m in DEFINITION.finditer(text)]
    spans.sort()

    def skipped(at: int) -> bool:
        return any(s <= at < e for s, e in spans)

    found = []
    for m in list(REFERENCE.finditer(text)) + list(LITERAL.finditer(text)):
        if skipped(m.start()):
            continue
        token = m.group(1)
        values = [token] if m.re is LITERAL else consts.find(token, crate, str(path))
        for value in values or []:
            if NAME.match(value) and "/" in value:
                line = text.count("\n", 0, m.start()) + 1
                found.append((m.start(), Use("mention", value, crate, f"{path.relative_to(root)}:{line}")))
    return found


ROW_FIELD = re.compile(r"\w+\.(\w+)")


def table_rows(expr: str, body: str, crate: str, ctx: Context, texts: list[tuple[Path, str]]) -> list[str]:
    """The names a call takes from a table of structs: for `spec.topic` in a
    function that names `INPUTS`, the `topic:` of each row of the crate's
    `const INPUTS: [InputSpec; N] = [...]`."""
    field_of = ROW_FIELD.fullmatch(expr.strip().lstrip("&"))
    if not field_of:
        return []
    out = []
    for const in sorted(set(re.findall(r"\b[A-Z][A-Z0-9_]+\b", body))):
        for path, text in texts:
            for m in re.finditer(rf"\bconst\s+{const}\s*:[^=]*=\s*&?\s*\[", text):
                table = text[m.end() - 1:matching(text, m.end() - 1, "[]")]
                for row in re.finditer(rf"\b{field_of.group(1)}:\s*([^,}}]+)", table):
                    out += resolve(row.group(1), crate, ctx, text, m.start(), str(path)) or []
    return out


def struct_rows(expr: str, text: str, body_start: int, crate: str, ctx: Context, texts: list[tuple[Path, str]]) -> list[str]:
    """The names a call takes from a struct it is handed: for `topics.turn` in a function with `topics: Topics`, the `turn:` of
    each `const NAME: Topics = Topics { ... }` of the crate."""
    of = re.fullmatch(r"&?(\w+)\.(\w+)", expr.strip())
    if not of:
        return []
    head = text[max(0, body_start - 1500):body_start]
    head = head[head.rfind("fn "):]
    kind = re.search(rf"\b{of[1]}\s*:\s*&?(?:\w+::)*([A-Z]\w*)", head)
    if not kind:
        return []
    out = []
    for path, other in texts:
        for m in re.finditer(rf"\bconst\s+\w+\s*:\s*{kind[1]}\s*=\s*{kind[1]}\s*\{{", other):
            row = re.search(rf"\b{of[2]}:\s*([^,}}]+)", other[m.end():matching(other, m.end() - 1)])
            out += (resolve(row[1], crate, ctx, other, m.start(), str(path)) or []) if row else []
    return out


def scan(files: dict[Path, tuple[str, str]], consts: Constants, root: Path):
    uses: list[Use] = []
    unresolved: list[Unresolved] = []
    by_crate: dict[str, list[tuple[Path, str]]] = {}
    for path, (crate, text) in files.items():
        by_crate.setdefault(crate, []).append((path, text))
    ctx = Context(consts, by_crate)
    for path, (crate, text) in files.items():
        read_spans: list[tuple[int, int]] = []
        loose: list[tuple[int, str, str]] = []  # (offset, kind, where) of unresolved calls
        for m in CALL.finditer(text):
            if m.group(1):
                kind, index = TOPIC_CALLS[m.group(1)]
            else:
                key = m.group(2).replace("service::", "").replace("action::", "")
                kind, index = SERVICE_CALLS[key]
            args = top_level_args(text, m.end() - 1)
            if not args or len(args) <= index:
                continue
            if kind in ("serve", "call") and len(args) < 3:
                continue  # not the bus's (reqwest's Client::new(), say)
            expr = args[index][0]
            line = text.count("\n", 0, m.start()) + 1
            where = f"{path.relative_to(root)}:{line}"
            names = resolve(expr, crate, ctx, text, m.start(), str(path))
            if names is None and (around := enclosing_fn(text, m.start())):
                names = table_rows(expr, text[around[2]:around[3]], crate, ctx, by_crate[crate]) or None
                names = names or struct_rows(expr, text, around[2], crate, ctx, by_crate[crate]) or None
            if names is None:
                if kind in ("serve", "call") and not re.search(r"name|service|topic|op|SERVICE|NAME", expr):
                    continue
                unresolved.append(Unresolved(kind, " ".join(expr.split())[:80], crate, where))
                loose.append((m.start(), kind, where))
                continue
            read_spans.append((args[index][1], args[index][1] + len(expr) + 8))
            for name in names:
                if NAME.match(name.replace("*", "x")):
                    uses.append(Use(kind, name, crate, where, looked=m.group(1) == "latest"))
        named = mentions(path, crate, text, consts, read_spans, root)
        uses += [u for _, u in named]
        # An unresolved call takes the names its own function names: the
        # table it loops over, the constants its closure is handed.
        for at, kind, where in loose:
            around = enclosing_fn(text, at)
            taken = []
            if around:
                _, _, start, end = around
                taken = [Use(kind, u.name, crate, where, via=u.where) for offset, u in named if start <= offset < end]
            uses += taken
            if not taken:
                next(u for u in unresolved if u.where == where).blind = True
    # A name taken from a function counts only as its own sort: a topic
    # (published or read somewhere) is never a service's, nor the reverse.
    sort = sorts(uses)
    uses = [u for u in uses if not u.via or sort.get(u.name, SORT[u.kind]) == SORT[u.kind]]
    return uses, unresolved


DECLARES = re.compile(r"\bfn\s+declaration\s*\([^)]*\)[^{;]*\{")
KIND = re.compile(r"\bKind::(Event|Latest)\b")
DECLARED = re.compile(r"\(\s*&?([\w:]+(?:\[\d+\])?)\s*,\s*&?(?:\w+::)*([A-Z]\w*)::declaration\(\)")


def events(files: dict[Path, tuple[str, str]], consts: Constants) -> set[str]:
    """The topics declared events, of which the bus keeps no last value: a
    type's `TOPIC` or `TOPICS` beside its `declaration`, and each `(topic,
    Type::declaration())` pair. One declared both ways is left out."""
    kinds: dict[str, set[str]] = {}
    of_type: dict[str, set[str]] = {}
    for path, (crate, text) in files.items():
        for m in IMPL.finditer(text):
            body = text[m.start():matching(text, m.end() - 1)]
            declares = DECLARES.search(body)
            if not declares:
                continue
            said = set(KIND.findall(body[declares.start():matching(body, declares.end() - 1)]))
            of_type.setdefault(m.group(1), set()).update(said)
            for name in ("TOPIC", "TOPICS"):
                for topic in consts.plain.get(name, {}).get((crate, m.group(1), str(path)), []):
                    kinds.setdefault(topic, set()).update(said)
    for path, (crate, text) in files.items():
        for m in DECLARED.finditer(text):
            for topic in consts.find(m.group(1), crate, str(path)) or []:
                kinds.setdefault(topic, set()).update(of_type.get(m.group(2), set()))
    return {topic for topic, said in kinds.items() if said == {"Event"}}


def never_kept(uses: list[Use], events: set[str], development: frozenset[str] = frozenset()) -> list[dict]:
    """The events whose last value is looked up, a row a topic and crate."""
    rows: dict[tuple[str, str], list[str]] = {}
    for u in uses:
        if u.looked and u.name in events and u.crate not in development:
            rows.setdefault((u.name, u.crate), []).append(u.where)
    return [{"name": name, "kind": "topic", "orphan": "never-kept", "by": [crate], "where": sorted(where)}
            for (name, crate), where in sorted(rows.items())]


SORT = {"publish": "topic", "read": "topic", "serve": "service", "call": "service", "mention": ""}


def sorts(uses: list[Use]) -> dict[str, str]:
    """Each name's sort, by the calls that name it outright."""
    out: dict[str, str] = {}
    for u in uses:
        if SORT[u.kind] and not u.via:
            out.setdefault(u.name, SORT[u.kind])
    return out


def crate_of(path: Path, crates: Path) -> Path:
    rel = path.relative_to(crates)
    return crates / rel.parts[0]


def package_name(crate_dir: Path) -> str:
    toml = crate_dir / "Cargo.toml"
    if toml.is_file():
        m = re.search(r'^\[package\][^\[]*?^name\s*=\s*"([^"]+)"', toml.read_text("utf-8"), re.M | re.S)
        if m:
            return m.group(1)
    return crate_dir.name


def binaries(crate_dir: Path) -> list[str]:
    """The executables a crate builds: its `[[bin]]`s, its package's own when
    it has src/main.rs, and src/bin's."""
    toml = crate_dir / "Cargo.toml"
    text = toml.read_text("utf-8") if toml.is_file() else ""
    out = re.findall(r'^\[\[bin\]\][^\[]*?^name\s*=\s*"([^"]+)"', text, re.M | re.S)
    if (crate_dir / "src" / "main.rs").is_file() and not any(
        re.search(rf'path\s*=\s*"src/main.rs"', b) for b in re.findall(r"^\[\[bin\]\][^\[]*", text, re.M)
    ):
        out.append(package_name(crate_dir))
    if (crate_dir / "src" / "bin").is_dir():
        out += [f.stem.replace("_", "-") for f in (crate_dir / "src" / "bin").glob("*.rs")]
    return out


def linked_by(toml: Path) -> str:
    """A crate's Cargo.toml without what only its tests link: that is no part of the program."""
    text = toml.read_text("utf-8")
    return re.sub(r"^\[dev-dependencies\]\n(?:(?!\[).*\n?)*", "", text, flags=re.M)


def development_crates(root: Path) -> set[str]:
    """The crates whose every executable is a development one
    (os/deploy/package-binaries.json): never on a lamp, so what they read
    or call answers no lamp program's topic."""
    listing = root / "deploy" / "package-binaries.json"
    if not listing.is_file():
        return set()
    development = set(json.loads(listing.read_text("utf-8")).get("development", []))
    out = set()
    for toml in sorted((root / "crates").glob("*/Cargo.toml")):
        bins = binaries(toml.parent)
        # A library others link stays: what it does, a lamp program does.
        library = (toml.parent / "src" / "lib.rs").is_file() and any(
            f'path = "../{toml.parent.name}"' in linked_by(other)
            for other in (root / "crates").glob("*/Cargo.toml")
            if other != toml and package_name(other.parent) not in development
        )
        if bins and not library and all(b in development or f"pai-{b}" in development for b in bins):
            out.add(package_name(toml.parent))
    return out


def load(root: Path) -> dict[Path, tuple[str, str]]:
    crates = root / "crates"
    names: dict[Path, str] = {}
    files: dict[Path, tuple[str, str]] = {}
    for path in sorted(crates.rglob("*.rs")):
        rel = path.relative_to(crates)
        if is_test_file(rel) or "target" in rel.parts:
            continue
        crate_dir = crate_of(path, crates)
        if crate_dir.name in TEST_PARTS or crate_dir.name in NOT_PROGRAMS:
            continue
        crate = names.setdefault(crate_dir, package_name(crate_dir))
        files[path] = (crate, strip_tests(strip_comments(path.read_text("utf-8", errors="replace"))))
    return files


# ── the report ──────────────────────────────────────────────────────────────

def matches(pattern: str, name: str) -> bool:
    return re.fullmatch(re.escape(pattern).replace(r"\*", "[^/]+"), name) is not None


def table(uses: list[Use]) -> dict[str, dict[str, dict[str, list[str]]]]:
    """name -> kind -> crate -> [where]."""
    out: dict[str, dict[str, dict[str, list[str]]]] = {}
    for u in uses:
        out.setdefault(u.name, {}).setdefault(u.kind, {}).setdefault(u.crate, []).append(u.where)
    return out


def skill_reads(root: Path) -> list[Use]:
    """Only count skills the scanned build puts on the lamp."""
    above = root.absolute().parent
    if not (above / "skills").is_dir():
        return []
    install = root / "crates/update/src/install.rs"
    source = strip_comments(install.read_text("utf-8"))
    shipped = re.search(r"\bconst\s+PRODUCT_SKILLS\s*:[^=]+?=\s*&\s*(\[.*?\])\s*;", source, re.S)
    if not shipped:
        raise ValueError(f"{install}: cannot read PRODUCT_SKILLS")
    # Rust's list of quoted ids, including a trailing comma, is a TOML array.
    names = tomllib.loads("skills = " + shipped[1])["skills"]
    out = []
    for skill in names:
        path = above / "skills" / skill / "skill.toml"
        # A page alone has no rule subscriptions.
        if not path.exists() and (path.parent / "SKILL.md").is_file():
            continue
        manifest = tomllib.loads(path.read_text("utf-8"))
        if not manifest.get("enabled", True):
            continue
        for name in manifest.get("permissions", {}).get("topics", []):
            # The subscription loop in pai-skills excludes LOCAL_CLOCK_TOPIC, and it tells `room/presence`
            # out of the world (`as_presence`).
            if NAME.match(name) and name not in ("clock/local", "room/presence"):
                out.append(Use("read", name, "pai-skills", str(path.relative_to(above))))
    return out


def orphans(uses: list[Use], unresolved: list[Unresolved], development: frozenset[str] = frozenset(),
            ends: dict[str, set[str]] | None = None, apart: dict[str, str] | None = None) -> list[dict]:
    """The orphans, by the rules in the module's doc. An unresolved call
    takes the names its own function names (see `scan`); a crate with an
    unresolved call whose function names none (`blind`) takes every name the
    crate names, for that call's kind. Other mentions make `named-only`.
    `ends`, when given, is filled with each name's ends that are there:
    publisher, reader (another program's), server, caller. `apart` gives the
    reader of each topic no program reads: the SDK's apps (sdk-read.tsv) or a
    person (by-hand.tsv)."""
    apart = apart or {}
    sort = sorts(uses)
    uses = [u for u in uses if u.crate not in development]
    by = table(uses)
    names = sorted(by)
    loose = {(u.crate, u.kind) for u in unresolved if u.blind and u.crate not in development}
    found = []

    def related(name: str) -> list[str]:
        return [o for o in names if o == name or matches(o, name) or matches(name, o)]

    def crates(name: str, kind: str) -> set[str]:
        seen = set()
        for other in related(name):
            seen |= set(by[other].get(kind, {}))
            if sort.get(other, SORT[kind]) == SORT[kind]:
                seen |= {c for c in by[other].get("mention", {}) if (c, kind) in loose}
        return seen

    def readers(name: str) -> tuple[set[str], set[str]]:
        """Who reads it (a read call seen), and who only names it in code,
        other than a crate that publishes it."""
        read, named, own = crates(name, "read"), set(), set()
        if name in apart:
            read.add(apart[name])
        for other in related(name):
            named |= set(by[other].get("mention", {}))
            own |= set(by[other].get("publish", {}))
        return read - own, named - own - read

    def where(name: str, kind: str) -> list[str]:
        return sorted(w for c in by[name].get(kind, {}).values() for w in c)[:3]

    for name in names:
        kinds = by[name]
        if ends is not None:
            there = set()
            if crates(name, "publish"):
                there.add("publisher")
            if readers(name)[0] or (not crates(name, "publish") and crates(name, "read")):
                there.add("reader")
            if crates(name, "serve"):
                there.add("server")
            if crates(name, "call"):
                there.add("caller")
            ends[name] = there
        if "publish" in kinds or "read" in kinds:
            pubs = crates(name, "publish")
            read, named = readers(name)
            if "publish" in kinds and not read:
                found.append({"name": name, "kind": "topic", "orphan": "named-only" if named else "unread",
                              "by": sorted(kinds["publish"]), "named": sorted(named), "where": where(name, "publish")})
            if "read" in kinds and not pubs:
                found.append({"name": name, "kind": "topic", "orphan": "unpublished",
                              "by": sorted(kinds["read"]), "where": where(name, "read")})
        if "serve" in kinds or "call" in kinds:
            servers = crates(name, "serve")
            # Any caller counts, the server's own crate's too: one binary
            # runs as two units at times (pai-eyes and its camera helper).
            if "serve" in kinds and not crates(name, "call"):
                named = set()
                for other in related(name):
                    named |= set(by[other].get("mention", {}))
                named -= servers
                found.append({"name": name, "kind": "service", "orphan": "named-only" if named else "uncalled",
                              "by": sorted(kinds["serve"]), "named": sorted(named), "where": where(name, "serve")})
            if "call" in kinds and not servers:
                found.append({"name": name, "kind": "service", "orphan": "unserved",
                              "by": sorted(kinds["call"]), "where": where(name, "call")})
    return found


# ── promised ends ───────────────────────────────────────────────────────────

ENDS = ("publisher", "reader", "server", "caller")
# The end an orphan is missing.
MISSING = {"unread": "reader", "unpublished": "publisher", "uncalled": "caller", "unserved": "server",
           # Nothing to wait for: no piece makes the bus keep an event.
           "never-kept": "last value"}


def missing(f: dict) -> str:
    if f["orphan"] == "named-only":
        return "reader" if f["kind"] == "topic" else "caller"
    return MISSING[f["orphan"]]


def read_awaited(path: Path) -> dict[tuple[str, str], str]:
    """awaited.tsv: one row a promised end, `NAME<TAB>END<TAB>PIECE`, END one
    of publisher, reader, server, caller; `#` starts a comment."""
    rows: dict[tuple[str, str], str] = {}
    for number, line in enumerate(path.read_text("utf-8").splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 3 or parts[1] not in ENDS or not NAME.match(parts[0]) or not parts[2].strip():
            raise ValueError(f"{path.name} line {number}: NAME, TAB, one of {', '.join(ENDS)}, TAB, the piece")
        if (parts[0], parts[1]) in rows:
            raise ValueError(f"{path.name} line {number}: {parts[0]} {parts[1]} twice")
        rows[(parts[0], parts[1])] = parts[2].strip()
    return rows


def read_apart(path: Path, what: str) -> dict[str, str]:
    """sdk-read.tsv or by-hand.tsv: one row a topic no program reads,
    `NAME<TAB>WHAT`, WHAT the kit's entries for it or what it shows; `#`
    starts a comment."""
    rows: dict[str, str] = {}
    for number, line in enumerate(path.read_text("utf-8").splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 2 or not NAME.match(parts[0]) or not parts[1].strip():
            raise ValueError(f"{path.name} line {number}: NAME, TAB, {what}")
        if parts[0] in rows:
            raise ValueError(f"{path.name} line {number}: {parts[0]} twice")
        rows[parts[0]] = parts[1].strip()
    return rows


def sdk_offered(root: Path, rows: dict[str, str], listing: str) -> None:
    """Every row is a topic each of the kit's catalogs carries, beside the
    os folder `root`: an app can read only what the kit offers."""
    if not rows:
        return
    for catalog in SDK_CATALOGS:
        path = root.absolute().parent / catalog
        if not path.is_file():
            raise ValueError(f"{listing}: no {catalog} to check its rows against")
        topics = json.loads(path.read_text("utf-8")).get("topics", {})
        for name in rows:
            if name not in topics:
                raise ValueError(f"{listing}: {name} is no topic of {catalog}, so no app reads it")


def awaited_status(found: list[dict], ends: dict[str, set[str]], rows: dict[tuple[str, str], str]):
    """The orphans the list excuses (each with its piece), and the rows whose
    end has come (to be taken out)."""
    excused = {key(f): rows[(f["name"], missing(f))] for f in found if (f["name"], missing(f)) in rows}
    arrived = sorted(row for row in rows if row[1] in ends.get(row[0], set()))
    return excused, arrived


def markdown(uses: list[Use], found: list[dict], unresolved: list[Unresolved], development: frozenset[str] = frozenset(),
             excused: dict[str, str] | None = None, apart: dict[str, str] | None = None) -> str:
    excused = excused or {}
    apart = apart or {}
    by = {n: k for n, k in table(uses).items() if set(k) - {"mention"}}
    lines = ["# Bus names: who puts each out, who takes it in", "",
             "Made by `os/tools/no-orphans/orphans.py` from the product code under "
             "`os/crates` (tests left out). A crate stands for its program; a library crate "
             "(pai-ipc) for the programs that link it. Development crates, never on a lamp, are "
             f"listed but never count: {', '.join(sorted(development)) or 'none'}.", ""]
    count = lambda o: sum(1 for f in found if f["orphan"] == o)
    lines += [f"- **Names:** {len(by)} ({sum(1 for k in by.values() if 'publish' in k or 'read' in k)} topics, "
              f"{sum(1 for k in by.values() if 'serve' in k or 'call' in k)} services).",
              f"- **Orphans:** {len(found)}: {count('unread')} topics nobody else reads or names, "
              f"{count('uncalled')} services nobody calls or names, {count('named-only')} named elsewhere "
              f"with no read or call seen, {count('unpublished')} topics read that nobody publishes, "
              f"{count('unserved')} services called that nobody serves, {count('never-kept')} events "
              f"whose last value is looked up.",
              f"- **Unresolved calls:** {len(unresolved)} (a name passed in a variable or a helper: listed at the end).", ""]
    lines += ["## Orphans", "",
              "`unread`: no other program reads it or names it. `uncalled`: nobody calls it or names it. "
              "`named-only`: other programs name it in their code (a table, a list, a helper's argument), "
              "but no read or call of it is seen; each needs a look. `unpublished`/`unserved`: read or "
              "called, and nobody puts it out. `never-kept`: an event whose last value is looked up "
              "(`latest`), which the bus never keeps: subscribe to it.", "",
              "| Name | Kind | Orphan | Put out or used by | Named by | Where |", "|---|---|---|---|---|---|"]
    for f in found:
        piece = excused.get(key(f))
        lines.append(f"| `{f['name']}` | {f['kind']} | {f['orphan']}{f' (awaited: {piece})' if piece else ''} | {', '.join(f['by'])} | "
                     f"{', '.join(f.get('named', [])) or ''} | {'<br>'.join('`'+w+'`' for w in f['where'])} |")
    lines += ["", "## Every name", "", "| Name | Out (publish / serve) | In (read / call) |", "|---|---|---|"]
    for name in sorted(by):
        k = by[name]
        out = sorted(set(k.get("publish", {})) | set(k.get("serve", {})))
        inn = sorted(set(k.get("read", {})) | set(k.get("call", {})))
        named = sorted(set(k.get("mention", {})) - set(out) - set(inn))
        if named:
            inn.append("named in " + ", ".join(named))
        if name in apart:
            inn.append(f"{apart[name]} ({LISTS[apart[name]]})")
        tag = " (service)" if ("serve" in k or "call" in k) else ""
        lines.append(f"| `{name}`{tag} | {', '.join(out) or '**none**'} | {', '.join(inn) or '**none**'} |")
    lines += ["", "## Unresolved calls", "",
              "A name passed in a variable. **From its function**: the call takes the names its own function "
              "names. **From its crate**: its function names none, so the crate's names are taken as the "
              "call's (the weakest reading, worth a closer look).", "",
              "| Kind | Expression | Crate | Where | Taken |", "|---|---|---|---|---|"]
    for u in sorted(unresolved, key=lambda u: u.where):
        expr = u.expr.replace("|", "\\|")
        lines.append(f"| {u.kind} | `{expr}` | {u.crate} | `{u.where}` | {'from its crate' if u.blind else 'from its function'} |")
    return "\n".join(lines) + "\n"


def key(f: dict) -> str:
    # A look-up is its own program's fault: another's of the same topic is new.
    by = f" by {f['by'][0]}" if f["orphan"] == "never-kept" else ""
    return f"{f['orphan']} {f['name']}{by}"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]), help="the os folder")
    ap.add_argument("--json", help="write every name, orphan and unresolved call as JSON here")
    ap.add_argument("--markdown", help="write the report here")
    ap.add_argument("--check", metavar="BASE_JSON",
                    help="the base's --json output: fail on an orphan neither the base nor the awaited list has, "
                         "and on an awaited row whose end has come")
    beside = Path(__file__).resolve().parent / "awaited.tsv"
    ap.add_argument("--awaited", default=str(beside) if beside.is_file() else None,
                    help="promised ends (default: awaited.tsv beside this script)")
    ap.add_argument("--sdk-read",
                    help="topics the SDK's apps read (default: tools/no-orphans/sdk-read.tsv under --root, "
                         "none when it has none)")
    ap.add_argument("--by-hand",
                    help="topics a person reads to find a fault (default: tools/no-orphans/by-hand.tsv under "
                         "--root, none when it has none)")
    args = ap.parse_args(argv)
    root = Path(args.root)
    if args.sdk_read is None:
        # The tree's own list, checked against the tree's own catalogs: a base
        # read by the change's script never meets the change's new rows.
        own = root / "tools" / "no-orphans" / "sdk-read.tsv"
        args.sdk_read = str(own) if own.is_file() else ""
    if args.by_hand is None:
        # The same for the topics read by hand: each tree by its own list.
        own = root / "tools" / "no-orphans" / "by-hand.tsv"
        args.by_hand = str(own) if own.is_file() else ""
    files = load(root)
    consts = collect_constants(files)
    uses, unresolved = scan(files, consts, root)
    uses += skill_reads(root)
    development = frozenset(development_crates(root))
    apps = read_apart(Path(args.sdk_read), "the kit's entries for it") if args.sdk_read else {}  # `--sdk-read ""`: none
    sdk_offered(root, apps, Path(args.sdk_read).name if args.sdk_read else "")
    people = read_apart(Path(args.by_hand), "what it shows") if args.by_hand else {}  # `--by-hand ""`: none
    if both := sorted(set(apps) & set(people)):
        raise ValueError(f"{', '.join(both)}: in sdk-read.tsv and by-hand.tsv; the SDK's apps are reader enough")
    apart = {name: SDK_READER for name in apps} | {name: HAND_READER for name in people}
    # A row is needed while the topic, published, has no program reading it.
    alone = {f["name"] for f in orphans(uses, unresolved, development)
             if f["kind"] == "topic" and f["orphan"] in ("unread", "named-only")}
    unneeded = sorted(set(apart) - alone)
    ends: dict[str, set[str]] = {}
    found = orphans(uses, unresolved, development, ends, apart)
    found += never_kept(uses, events(files, consts), development)
    rows = read_awaited(Path(args.awaited)) if args.awaited else {}  # `--awaited ""`: none
    excused, arrived = awaited_status(found, ends, rows)
    if args.json:
        Path(args.json).write_text(json.dumps({
            "names": table(uses),
            "orphans": found,
            "unresolved": [u.__dict__ for u in unresolved],
        }, indent=1, sort_keys=True) + "\n", "utf-8")
    if args.markdown:
        Path(args.markdown).write_text(markdown(uses, found, unresolved, development, excused, apart), "utf-8")
    if args.check:
        base = json.loads(Path(args.check).read_text("utf-8"))
        known = {key(f) for f in base["orphans"]}
        new = [f for f in found if key(f) not in known and key(f) not in excused]
        waiting = [f for f in found if key(f) not in known and key(f) in excused]
        gone = sorted(known - {key(f) for f in found})
        for f in new:
            print(f"NEW ORPHAN: {f['kind']} `{f['name']}` is {f['orphan']} "
                  f"({', '.join(f['by'])}; {f['where'][0] if f['where'] else ''})")
        for name, end in arrived:
            print(f"ARRIVED: `{name}` has its {end} now; take its line out of awaited.tsv in this change")
        for f in waiting:
            print(f"awaited: {f['kind']} `{f['name']}` is {f['orphan']}, its {missing(f)} promised by {excused[key(f)]}")
        for name in unneeded:
            print(f"NOT NEEDED: `{name}` has a program reading it, or nothing publishes it; "
                  f"take its line out of {LISTS[apart[name]]} in this change")
        for k in gone:
            print(f"no longer an orphan: {k}")
        print(f"{len(found)} orphans here, {len(known)} on the base: {len(new)} new, {len(waiting)} awaited, "
              f"{len(arrived)} awaited ends arrived, {len(gone)} gone, {len(apps)} read by the SDK's apps, {len(people)} by hand")
        return 1 if new or arrived or unneeded else 0
    for f in found:
        piece = excused.get(key(f))
        print(f"{f['orphan']:12} {f['kind']:8} {f['name']}  ({', '.join(f['by'])})" + (f"  awaited: {piece}" if piece else ""))
    for name, end in arrived:
        print(f"arrived: `{name}` has its {end}; its awaited.tsv line can go")
    for name in unneeded:
        print(f"not needed: `{name}`'s {LISTS[apart[name]]} line can go")
    used = sum(1 for k in table(uses).values() if set(k) - {"mention"})
    print(f"{used} names, {len(found)} orphans, {len(unresolved)} unresolved calls")
    return 0


if __name__ == "__main__":
    sys.exit(main())
