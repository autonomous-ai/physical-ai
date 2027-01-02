#!/usr/bin/env python3
"""What `pai-thought` and `pai-mind` take in, and whether `world/state` has it already (os/docs/inputs.md).

    inputs.py            writes the page
    inputs.py --check    writes nothing; exits 1 and says why when a program takes in something inputs.tsv doesn't name, when
                         a line of it no longer fits the code, or when the page is an old one

What a program reads comes from the code, by the same scan as its own page (pages.py). A topic is taken twice when
`pai-world` reads it as well: then `world/state` is to tell what is needed of it, and the program to take it from there. Those that
are still taken twice stand in inputs.tsv by name, `open` with who mends it or `kept` with why it stays. All else that
doesn't come from `pai-world` stands there too, `beside`, with where it belongs. Python only: nothing is built.
"""
import argparse
import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORLD = "pai-world"
READERS = ("pai-thought", "pai-mind")
KINDS = ("open", "kept", "beside")
PAGE, LIST = "os/docs/inputs.md", "os/tools/program-pages/inputs.tsv"


def pages():
    spec = importlib.util.spec_from_file_location("pages", HERE / "pages.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Package:
    """What pages.py needs to know of a program to follow its reads. Cargo isn't asked: a program without a crate of its
    own name is none of the three looked at here."""

    def __init__(self, name, crate):
        self.package, self.crate, self.entry = name, crate, crate / "src/main.rs"


def reads(repo, saved):
    """{program: the topics it reads} of the three, from the code."""
    by = pages()
    manifest = json.loads((repo / "os/deploy/package-binaries.json").read_text())
    homes = by.crates(repo)
    programs = {name: Package(name, homes[name]) for name in manifest["core"] + manifest["optional"] if name in homes}
    names = by.product_scan(by.scan(repo, saved), programs)
    links = by.Ends(repo, by.design(repo), names, homes, programs)
    return {program: {name for name in links.of(program, "read") if program in links.at(name, "read")[0]}
            for program in (WORLD, *READERS)}


def listed(text):
    """{(program, topic): (kind, words)} of inputs.tsv, and what is wrong with its lines."""
    rows, why = {}, []
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 4 or not all(part.strip() for part in parts):
            why.append(f"inputs.tsv line {number}: program, topic, kind and words, with a tab between them")
        elif parts[0] not in READERS or parts[2] not in KINDS:
            why.append(f"inputs.tsv line {number}: the program is one of {', '.join(READERS)}, the kind one of {', '.join(KINDS)}")
        elif (parts[0], parts[1]) in rows:
            why.append(f"inputs.tsv line {number}: {parts[0]} has {parts[1]} already")
        else:
            rows[parts[0], parts[1]] = (parts[2], parts[3])
    return rows, why


def from_world(topic):
    return topic.startswith("world/")


def problems(read, rows):
    why = []
    for program in READERS:
        for topic in sorted(read[program]):
            kind = rows.get((program, topic), (None,))[0]
            if from_world(topic):
                continue
            if topic in read[WORLD]:
                if kind not in ("open", "kept"):
                    why.append(f"{program} takes {topic} from its source, and pai-world reads it too: take it from world/state")
            elif kind != "beside":
                why.append(f"{program} takes {topic}, which pai-world doesn't read: say in inputs.tsv where it belongs, as `beside`")
    for (program, topic), (kind, _) in sorted(rows.items()):
        if topic not in read[program] or from_world(topic):
            why.append(f"inputs.tsv: {program} doesn't take {topic} any more, so its line can go")
    return why


def page(read, rows, table):
    twice = {program: {t for t in read[program] if t in read[WORLD] and not from_world(t)} for program in READERS}
    out = ["# What the thinking and the talk take in", "",
           "<!-- made by os/tools/program-pages/inputs.py from the code and inputs.tsv, not by hand -->", "",
           "`world/state` is what the lamp knows of now, and `happened` in it is what came to pass, each thing once and with its "
           "number ([world.md](world.md)). `pai-thought` and `pai-mind` are to take what is so from there. This page has all that "
           "they read today, by the code. A topic is **taken twice** when `pai-world` reads it too. That alone "
           "doesn't say that all of it is in `world/state`: what is still missing there stands beside it.", "",
           "A new one that is taken twice turns the check red (`inputs.py --check`), and so does a line of "
           f"[`inputs.tsv`](../../{LIST}) whose topic isn't read any more. Whoever does need one more says there why.", ""]
    head = ("", *(f"`{program}`" for program in READERS))
    count = lambda program, kind: str(sum(1 for t in read[program] if rows.get((program, t), ("",))[0] == kind))
    out += table(head, [
        ("Topics it reads", *(str(len(read[p])) for p in READERS)),
        ("From `pai-world`", *(str(sum(map(from_world, read[p]))) for p in READERS)),
        ("Taken twice, to be mended", *(count(p, "open") for p in READERS)),
        ("Taken twice on purpose", *(count(p, "kept") for p in READERS)),
        ("Not in `world/state`", *(count(p, "beside") for p in READERS))])
    for program in READERS:
        out += [f"## `{program}`", ""]
        for title, kind, column in (("Taken twice, to be mended", "open", "What becomes of it"),
                                    ("Taken twice on purpose", "kept", "Why it stays"),
                                    ("Not in `world/state`", "beside", "What it is, and where it belongs")):
            of = [(f"`{topic}`", rows[program, topic][1]) for topic in sorted(read[program])
                  if rows.get((program, topic), ("",))[0] == kind]
            if of:
                out += [f"**{title}**", ""] + table(("Topic", column), of)
    return "\n".join(out).rstrip() + "\n"


def main(argv=None):
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--repo", type=pathlib.Path, default=REPO)
    ask.add_argument("--scan", type=pathlib.Path, help="no-orphans' --json output for this checkout, to save its 45 s")
    args = ask.parse_args(argv)
    repo = args.repo.resolve()
    read = reads(repo, args.scan)
    rows, why = listed((repo / LIST).read_text())
    why += problems(read, rows)
    if not why:
        text = page(read, rows, pages().table)
        if not args.check:
            (repo / PAGE).write_text(text)
        elif not (repo / PAGE).is_file() or (repo / PAGE).read_text() != text:
            why.append(f"{PAGE} is an old one: run os/tools/program-pages/inputs.py")
    print("\n".join(why) if why else "inputs: " + ", ".join(f"{p} {len(read[p])}" for p in READERS) + " topics, each with its place")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
