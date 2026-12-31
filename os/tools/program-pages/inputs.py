#!/usr/bin/env python3
"""What each program takes in, and whether `world/state` has it already (os/docs/inputs.md).

    inputs.py            writes the page
    inputs.py --check    writes nothing; exits 1 and says why when a program takes a topic from its source that `pai-world`
                         reads too and inputs.tsv doesn't name, when a line of it no longer fits the code, or when the page
                         is an old one

What a program reads comes from the code, by the same scan as its own page (pages.py). A topic is taken twice when
`pai-world` reads it as well and the program doesn't say it itself: then `world/state` is to tell what is needed of it, and
the program to take it from there. Those that are still taken twice stand in inputs.tsv by name, `open` with what becomes of
it, or `kept` with why it stays. For the two that think and talk each topic `pai-world` doesn't read stands there as well,
`beside`, with where it belongs. Python only: nothing is built.
"""
import argparse
import collections
import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORLD = "pai-world"
MINDS = ("pai-thought", "pai-mind")
KINDS = ("open", "kept", "beside")
PAGE, LIST = "os/docs/inputs.md", "os/tools/program-pages/inputs.tsv"


def pages():
    spec = importlib.util.spec_from_file_location("pages", HERE / "pages.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Package:
    """What pages.py needs to know of a program to follow its reads, without asking cargo."""

    def __init__(self, name, crate):
        self.package, self.crate, self.entry = name, crate, crate / "src/main.rs"


def ends(repo, saved):
    """({program: the topics it reads}, {program: those of them it says itself}, the programs that can't be looked at:
    they have no crate of their own name), from the code."""
    by = pages()
    manifest = json.loads((repo / "os/deploy/package-binaries.json").read_text())
    homes = by.crates(repo)
    names = manifest["core"] + manifest["optional"]
    programs = {name: Package(name, homes[name]) for name in names if name in homes}
    topics = by.product_scan(by.scan(repo, saved), programs)
    links = by.Ends(repo, by.design(repo), topics, homes, programs)
    at = lambda program, kind: {t for t in links.of(program, kind) if program in links.at(t, kind)[0]}
    read = {program: at(program, "read") for program in programs}
    own = {program: read[program] & at(program, "publish") for program in programs}
    return read, own, [name for name in names if name not in homes]


def listed(text):
    """{(program, topic): (kind, words)} of inputs.tsv, and what is wrong with its lines."""
    rows, why = {}, []
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 4 or not all(part.strip() for part in parts):
            why.append(f"inputs.tsv line {number}: program, topic, kind and words, with a tab between them")
        elif parts[2] not in KINDS or parts[2] == "beside" and parts[0] not in MINDS:
            why.append(f"inputs.tsv line {number}: the kind is open or kept, or beside for {' and '.join(MINDS)}")
        elif (parts[0], parts[1]) in rows:
            why.append(f"inputs.tsv line {number}: {parts[0]} has {parts[1]} already")
        else:
            rows[parts[0], parts[1]] = (parts[2], parts[3])
    return rows, why


def from_world(topic):
    return topic.startswith("world/")


def problems(read, own, rows):
    why = []
    for program in sorted(set(read) - {WORLD}):
        for topic in sorted(t for t in read[program] if not from_world(t)):
            kind = rows.get((program, topic), (None,))[0]
            if topic in read[WORLD]:
                if kind not in ("open", "kept") and topic not in own[program]:
                    why.append(f"{program} takes {topic} from its source, and pai-world reads it too: take it from world/state")
            elif kind != "beside" and program in MINDS:
                why.append(f"{program} takes {topic}, which pai-world doesn't read: say in inputs.tsv where it belongs, as `beside`")
    for (program, topic), (kind, _) in sorted(rows.items()):
        if topic not in read.get(program, ()) or from_world(topic):
            why.append(f"inputs.tsv: {program} doesn't take {topic} any more, so its line can go")
        elif kind != "beside" and topic not in read[WORLD]:
            why.append(f"inputs.tsv: pai-world doesn't read {topic}, so {program} can't take it from there: it is no `{kind}`")
    return why


def page(read, rows, unseen, table):
    out = ["# What each program takes in beside `world/state`", "",
           "<!-- made by os/tools/program-pages/inputs.py from the code and inputs.tsv, not by hand -->", "",
           "`world/state` is what the lamp knows of now, and `happened` in it is what came to pass, each thing once and with its "
           "number ([world.md](world.md)). A program is to take from there what is so. This page has, by the code, who still "
           "goes round it. A topic is **taken twice** when `pai-world` reads it too, and the program doesn't say it itself. "
           "That alone doesn't say that all of it is in `world/state`: what is still missing there stands beside it.", "",
           "A new one that is taken twice turns the check red (`inputs.py --check`), and so does a line of "
           f"[`inputs.tsv`](../../{LIST}) whose topic isn't read any more. Whoever does need one more says there why.", ""]
    of = collections.defaultdict(lambda: collections.defaultdict(lambda: collections.defaultdict(list)))
    count = collections.Counter()
    for (program, topic), (kind, words) in sorted(rows.items()):
        of[kind][words][program].append(topic)
        count[program, kind] += 1
    programs = sorted((p for p in read if p != WORLD and read[p]), key=lambda p: (-count[p, "open"], -count[p, "kept"], p))
    lines = [(f"`{p}`", str(len(read[p])), "yes" if any(map(from_world, read[p])) else "–", str(count[p, "open"]), str(count[p, "kept"]))
             for p in programs]
    whole = lambda kind: str(sum(count[p, kind] for p in programs))
    lines.append(("**all**", "", "", f"**{whole('open')}**", f"**{whole('kept')}**"))
    out += table(("Program", "Topics it reads", "Reads the world", "Taken twice, to be mended", "Taken twice on purpose"), lines)
    if unseen:
        out += ["Not looked at, as they have no crate of their own name: " + ", ".join(f"`{name}`" for name in unseen) + ".", ""]
    for title, kind, column in (("Taken twice, to be mended", "open", "What becomes of it"),
                                ("Taken twice on purpose", "kept", "Why it stays"),
                                ("Not in `world/state`: what the thinking and the talk take beside it", "beside", "What it is")):
        if of[kind]:
            out += [f"## {title}", ""] + table((column, "Program", "Topics"), [
                (words if not n else "", f"`{program}`", " ".join(f"`{topic}`" for topic in topics))
                for words, takers in of[kind].items() for n, (program, topics) in enumerate(takers.items())])
    return "\n".join(out).rstrip() + "\n"


def main(argv=None):
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--repo", type=pathlib.Path, default=REPO)
    ask.add_argument("--scan", type=pathlib.Path, help="no-orphans' --json output for this checkout, to save its 45 s")
    args = ask.parse_args(argv)
    repo = args.repo.resolve()
    read, own, unseen = ends(repo, args.scan)
    rows, why = listed((repo / LIST).read_text())
    why += problems(read, own, rows)
    if not why:
        text = page(read, rows, unseen, pages().table)
        if not args.check:
            (repo / PAGE).write_text(text)
        elif not (repo / PAGE).is_file() or (repo / PAGE).read_text() != text:
            why.append(f"{PAGE} is an old one: run os/tools/program-pages/inputs.py")
    kinds = collections.Counter(kind for kind, _ in rows.values())
    print("\n".join(why) if why else f"inputs: {len(read)} programs, taken twice {kinds['open']} to be mended and {kinds['kept']} on purpose")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
