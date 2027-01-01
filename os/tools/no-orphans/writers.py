#!/usr/bin/env python3
"""Every topic the bridge offers to programs, and every field of a released
type on one, has a writer.

    python3 -B os/tools/no-orphans/writers.py [--root os]

A program that waits for a topic nobody writes waits for ever, and one that
reads a field nobody sets takes "nothing" for an answer. So:

- a topic has a writer when a lamp program opens it for writing (as
  orphans.py resolves it). It is looked up by the topic, never by its type:
  another type may be written on the same topic.
- a field has a writer when a lamp program builds its type with a value for
  it that isn't always empty.

What this can't see from the code (a value set after the type is built, a
message made as JSON, a topic handed over as a value) has a row in
writers.tsv: the file, and the piece of code there that writes it. The piece
must still be there. What nobody writes has a row that says so in one
sentence. A row that isn't needed any more fails too.

It doesn't look at the values of an enum, nor whether the code that writes
ever runs.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import orphans as code  # noqa: E402

ROWS = Path(__file__).resolve().parent / "writers.tsv"
NOBODY = "-"
EMPTY = re.compile(
    r'^(None|false|0|0\.0|Vec::new\(\)|vec!\[\]|String::new\(\)|(\w+::)*default\(\)|BTree(Map|Set)::new\(\)|'
    r'"".(into|to_owned|to_string)\(\)|\[\])$')
NAME = re.compile(r"\b[A-Za-z]\w*")
# What a name before a brace is when it builds nothing.
NOT_BUILT = re.compile(r"(\b(struct|enum|impl|for|trait|mod|fn|union|dyn|let|match)|->)\s+(\w+::)*$")


def split(text: str, at: str) -> list[str]:
    """`text` cut at each `at` that stands in no bracket and no string."""
    parts, depth, start, i = [], 0, 0, 0
    while i < len(text):
        c = text[i]
        if c == '"':
            i += 1
            while i < len(text) and text[i] != '"':
                i += 2 if text[i] == "\\" else 1
        elif c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == at and depth == 0:
            parts.append(text[start:i])
            start = i + 1
        i += 1
    return [part.strip() for part in (*parts, text[start:]) if part.strip()]


def fields_of(shape: str) -> set[str]:
    """The fields of a shape in `api.d.ts`, of each of its forms."""
    found = set()
    for form in re.findall(r"\{(.*?)\}(?=\s*(?:\||&|$))", shape):
        for part in split(form.replace("<", "(").replace(">", ")"), ";"):
            if m := re.match(r'"?([\w$]+)"?\??:', part):
                found.add(m[1])
    return found


def offered(bridge: Path) -> list[str]:
    listed = re.search(r"pub const OFFERED[^=]*=\s*&?\[(.*?)\n\];", (bridge / "src/offered.rs").read_text("utf-8"), re.S)
    if not listed:
        raise ValueError("sdk/bridge/src/offered.rs has no OFFERED list")
    return re.findall(r'"([a-z0-9_/]+)"', code.strip_comments(listed[1]))


def released_fields(sdk: Path, topics: list[str]) -> dict[str, list[str]]:
    """`Type.field` of each released type that a message of an offered topic has, with those topics."""
    declared = (sdk / "js/src/api.d.ts").read_text("utf-8")
    types = dict(re.findall(r"(?m)^export type (\w+) = (.*);$", declared))
    of = dict(re.findall(r'(?m)^  readonly \w+: Topic<"([^"]+)", (.*)>;$', declared))
    released = json.loads((sdk / "reference/released.json").read_text("utf-8"))["types"]
    used: dict[str, list[str]] = {}

    def walk(shape: str, topic: str) -> None:
        for name in NAME.findall(re.sub(r'"[^"]*"', "", shape)):
            if name in types and topic not in used.setdefault(name, []):
                used[name].append(topic)
                walk(types[name], topic)

    for topic in topics:
        walk(of.get(topic, ""), topic)
    return {f"{name}.{field}": on for name, on in used.items()
            for field in sorted(fields_of(released.get(name, "")) & fields_of(types[name]))}


def built(files: dict, names: set[str], development: set[str]) -> set[str]:
    """Each `Type.field` that a lamp program builds with a value that isn't always empty."""
    found = set()
    for crate, text in files.values():
        if crate in development:
            continue
        other = {m[2]: m[1] for m in re.finditer(r"\b(\w+) as (\w+)\b", text) if m[1] in names}
        for m in re.finditer(r"\b(?:([A-Z]\w*)::)?([A-Z]\w*)\s*\{", text):
            if NOT_BUILT.search(text[max(0, m.start() - 40):m.start()]):
                continue
            both = (code.impl_type(text, m.start()) or "" if n == "Self" else other.get(n, n) for n in m.groups() if n)
            name = next((n for n in both if n in names), None)
            end = code.matching(text, m.end() - 1)
            if name is None or end < 0 or re.match(r"\s*(=>|=[^=]|\|\s)", text[end + 1:end + 20]):
                continue
            for part in split(text[m.end():end], ","):
                part = re.sub(r"^(#\[[^\]]*\]\s*)+", "", part)
                if part.startswith("..") or re.match(r"pub\b", part):
                    continue
                field, _, value = part.removeprefix("r#").partition(":")
                if not EMPTY.match(" ".join(value.split())):
                    found.add(f"{name}.{field.strip()}")
    return found


def read_rows(path: Path) -> dict[str, tuple[str, str]]:
    rows = {}
    for number, line in enumerate(path.read_text("utf-8").splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 3 or not all(parts) or parts[0] in rows:
            raise ValueError(f"{path.name}:{number}: NAME, FILE or {NOBODY}, and the code there or a sentence; one row a name")
        rows[parts[0]] = (parts[1], parts[2])
    return rows


def faults(root: Path, rows: dict[str, tuple[str, str]]) -> list[str]:
    root = root.resolve()
    sdk = root.parent / "sdk"
    files, development = code.load(root), code.development_crates(root)
    uses, _ = code.scan(files, code.collect_constants(files), root)
    topics = offered(sdk / "bridge")
    fields = released_fields(sdk, topics)
    seen = {use.name for use in uses if use.kind == "publish" and use.crate not in development}
    seen |= built(files, {name.split(".")[0] for name in fields}, development)
    said = []
    for name in (*topics, *fields):
        what = f"{name} (on {', '.join(fields[name][:3])})" if name in fields else name
        where, piece = rows.get(name, ("", ""))
        if not where:
            if name not in seen:
                said.append(f"{what}: no writer found. Open the code: name the place in {ROWS.name}, or say there that nobody writes it")
        elif name in seen:
            said.append(f"{what}: its writer is found without the row in {ROWS.name}: take the row out")
        elif where != NOBODY:
            path = root.parent / where
            text = code.strip_tests(code.strip_comments(path.read_text("utf-8"))) if path.is_file() else ""
            if " ".join(piece.split()) not in " ".join(text.split()):
                said.append(f"{what}: {where} no longer has `{piece}`. Who writes it now?")
    said += [f"{name}: a row in {ROWS.name} for no offered topic and no released field: take it out"
             for name in rows if name not in topics and name not in fields]
    return said


def main() -> int:
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    asked.add_argument("--rows", type=Path, default=ROWS)
    given = asked.parse_args()
    said = faults(given.root, read_rows(given.rows))
    print("\n".join(said) or "every offered topic and every released field has a writer, or a row that says nobody writes it")
    return 1 if said else 0


if __name__ == "__main__":
    sys.exit(main())
