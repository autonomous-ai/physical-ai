#!/usr/bin/env python3
"""What each program takes in, and whether `world/state` has it already (os/docs/inputs.md).

    inputs.py            writes the page
    inputs.py --check    writes nothing; exits 1 and says why when a program takes a topic from its source that `pai-world`
                         reads too and inputs.tsv doesn't name, when a line of it no longer fits the code, or when the page
                         is an old one

What a program reads comes from the code, by the same scan as its own page (pages.py). A topic is taken twice when
`pai-world` reads it as well and it isn't the program's own word alone: then `world/state` is to tell what is needed of it, and
the program to take it from there. Those that are still taken twice stand in inputs.tsv by name, `open` with what becomes of
it, `kept` with why it stays, or `back` where the program goes by the world and by the topic only while the world is silent or
late. A `back` names each file that reads the topic, once there are two: what holds for one reader needn't hold for the other. For the two that think and talk each topic `pai-world` doesn't read stands there as well,
`beside`, with where it belongs. Python only: nothing is built.
"""
import argparse
import functools
import collections
import importlib.util
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORLD = "pai-world"
MINDS = ("pai-thought", "pai-mind")
PEOPLE = "memory/people/<person>"
# It holds the two ways of a setting against each other for the journal, and gives nobody what the topic said.
COMPARES = "crates/ipc/src/world_parts.rs"
KINDS = ("open", "kept", "back", "beside")
PAGE, LIST = "os/docs/inputs.md", "os/tools/program-pages/inputs.tsv"


TESTS = re.compile(r"#\[cfg\(test\)\]\n(?:pub(?:\([^)]*\))? )?mod \w+(?:;\n?| \{\n.*?^\}\n?)", re.S | re.M)


def pages():
    spec = importlib.util.spec_from_file_location("pages", HERE / "pages.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Package:
    """What pages.py needs to know of a program to follow its reads, without asking cargo."""

    def __init__(self, name, crate):
        self.package, self.crate, self.entry = name, crate, crate / "src/main.rs"


def by_lists(code, topic_of):
    """The topics a program reads by way of a list: every name in a constant list of topics that it walks through. One it
    only looks something up in (`contains`) is none. `topic_of` has the topic of each type that has one."""
    found = set()
    for name, inside in re.findall(r"(?:const|static) (\w+): (?:&(?:'static )?)?\[&(?:'static )?str(?:; ?\w+)?\] =\s*&?\[(.*?)\];", code, re.S):
        topics = set(re.findall(r'"([a-z_]+(?:/[a-z_]+)+)"', inside))
        topics |= {topic_of[kind] for kind in re.findall(r"(\w+)::TOPIC\b", inside) if kind in topic_of}
        walked = re.compile(rf"\bin &?(?:\w+::)*{name}\b|\b{name}\s*\.(?:iter|into_iter|map)\(|\| (?:\w+::)*{name}\)")
        if topics and any(name in line and walked.search(line) for line in code.splitlines()):
            found |= topics
    return found


def of_types(code):
    """{type: its topic}, for each `impl` with a `TOPIC` of its own."""
    return {kind: topic for kind, body in re.findall(r"^impl (\w+) \{\n(.*?)^\}", code, re.S | re.M)
            for topic in re.findall(r'pub const TOPIC: &(?:\'static )?str = "([^"]+)"', body)[:1]}


@functools.lru_cache(maxsize=None)
def blocks_of(code):
    """{a type or a function at the left edge of a file: ({its lines' numbers}, {the functions called in it, no methods})}."""
    blocks, name = {}, None
    for number, text in enumerate(code.splitlines(), 1):
        begins = text[:1] not in " /#}" and re.match(
            r"impl(?:<[^>]*>)? (?:[\w:]+(?:<[^>]*>)? for )?(\w+)|(?:pub(?:\([^)]*\))? )?(?:async )?fn (\w+)", text)
        name = (begins[1] or begins[2]) if begins else name
        if name:
            lines, calls = blocks.setdefault(name, (set(), set()))
            lines.add(number)
            calls.update(re.findall(r"(?<![.\w])(\w+)\(", text))
        if text.startswith("}"):
            name = None
    return blocks


def helpers_at(code, line):
    """Whoever listens by that line of a file, by the names another crate can use: the type or the function it stands in,
    and those of the same file that call this function."""
    blocks, found = blocks_of(code), set()
    more = {name for name, (lines, _) in blocks.items() if line in lines}
    while more:
        found |= more
        more = {name for name, (_, calls) in blocks.items() if name not in found and calls & more}
    return found


def asked_at(code, line):
    """The method that line of a file stands in: for a message's own type, which whoever says it uses as well."""
    above = re.findall(r"^    (?:pub(?:\([^)]*\))? )?(?:async )?fn (\w+)", "\n".join(code.splitlines()[:line]), re.M)
    return above[-1] if above else ""


def by_helpers(code, helpers):
    """The topics a program listens to by a type or a function of another crate, `helpers` being {(crate, module, name): topics}."""
    used = set(re.findall(r"\bpai_(\w+)::(\w+)::(\w+)", code))
    for crate, names in re.findall(r"\buse pai_(\w+)::\{([^;]*)\};", code):
        used |= {(crate, module, name) for module, inside in re.findall(r"\b(\w+)::\{([^{}]*)\}", names) for name in re.findall(r"\w+", inside)}
        used |= {(crate, module, name) for module, name in re.findall(r"\b(\w+)::(\w+)", names)}
        # `own::{self, take}` and a bare `own`: what the code calls by that module's name.
        for module in set(re.findall(r"\b([a-z]\w*)(?=::\{\s*self\b|\s*(?:,|$))", names)):
            used |= {(crate, module, name) for name in re.findall(rf"(?<![\w:]){module}::(\w+)", code)}
    used |= {(crate, module, name) for crate, module, names in re.findall(r"\buse pai_(\w+)::(\w+)::\{([^;]*)\};", code)
             for name in re.findall(r"\w+", names)}
    # A type may be named without its module, where its crate hands it on: `pai_msgs::ConsentFollow`.
    short = set(re.findall(r"\bpai_(\w+)::([A-Z]\w+)", code))
    short |= {(crate, name) for crate, names in re.findall(r"\buse pai_(\w+)::\{([^;]*)\};", code) for name in re.findall(r"\b[A-Z]\w+", names)}
    return set().union(*(topics for (crate, module, name), topics in helpers.items()
                         if "::" in name and re.search(rf"\b{name}\(", code) or (crate, module, name) in used or name[0].isupper() and (crate, name) in short))


def by_a_name(msgs, files):
    """{(crate, module, function): the topic, with {} for its last part}: whoever outside `msgs` is given a part's name and reads what that
    part says, `bus.latest(&ActHolds::topic(part))`. The scan sees no name there, only who calls it has one."""
    made = {kind: topic for kind, body in re.findall(r"^impl (\w+) \{\n(.*?)^\}", msgs, re.S | re.M)
            for name, topic, last in re.findall(r'pub fn topic\((\w+): &str\) -> String \{\s*format!\("([a-z_/]+/)\{(\w+)\}"\)\s*\}', body) if name == last}
    return {(crate, module, function): made[kind] + "{}" for (crate, module), code in files.items()
            for function, takes, body in re.findall(r"^pub fn (\w+)\(([^)]*)\)[^{;]*\{\n(.*?)^\}", code, re.S | re.M)
            for kind, given in re.findall(r"\.(?:latest|subscribe)\w*\(\s*&?(?:\w+::)*(\w+)::topic\((\w+)\)", body)
            if kind in made and re.search(rf"\b{given}: &str", takes)}


def named_to(code, helpers):
    """The topics a program reads by giving such a function a part's name: `act_ends::held(bus, "tasks")`."""
    return {topic.format(part) for (_, module, function), topic in helpers.items()
            for part in re.findall(rf'\b{module}::{function}\([^;"]*"(\w+)"', code)}


def readers_of(code):
    """The functions and closures of a file that listen to the topic they are given, by themselves or by handing it to another of them."""
    word = r"\b(\w+): &(?:'static )?str\b"
    made = [(name, re.findall(word, args), body) for name, args, body in re.findall(
        r"\bfn (\w+)(?:<[^>]*>)?\(((?:[^()]|\([^()]*\))*)\)[^{;]*\{(.*?)\n {0,4}\}", code, re.S)]
    made += [(name, re.findall(r"(\w+)\s*(?::[^,]*)?(?:,|$)", args), body) for name, args, body in re.findall(r"\blet (\w+) = \|([^|]*)\| (.*?);\n", code, re.S)]
    found, before = set(), None
    while found != before:
        before = set(found)
        by = "|".join(sorted(found)) or "(?!)"
        for name, words, body in made:
            for one in words:
                if re.search(rf"\.(?:latest|subscribe\w*)\(\s*&?{one}\b|\b(?:{by})(?:::<.*?>)?\((?:[^;{{]*?,)?\s*{one}\b", body):
                    found.add(name)
    return found


def by_own_functions(files, topic_of):
    """The topics a program names to a function of its own that reads the one it is given."""
    found, every = set(), {}
    for code in files:
        every[code] = readers_of(code)
    shared = {name for code, names in every.items() for name in names if re.search(rf"\bpub(?:\([^)]*\))? fn {name}\b", code)}
    for code in files:
        # A topic may have been given a name first, with others: `let (pages, changed) = (A::TOPIC, B::TOPIC);`.
        called = {}
        for names, those in re.findall(r"\blet \(([\w, ]+)\) = \(([\w:, ]+)\);", code):
            called.update(zip(names.split(", "), those.split(", ")))
        for name in every[code] | {name for name in shared if not re.search(rf"\bfn {name}\b", code)}:
            for call in re.findall(r"\b%s(?:::<.*?>)?\(([^;{]*?)\)" % name, code):
                call = re.sub(r"(?<![\w:.])\w+\b(?!::)", lambda one: called.get(one[0], one[0]), call)
                found |= {topic_of[one] for one in re.findall(r"\b(\w+)::TOPIC\b", call) if one in topic_of}
        # And those it puts into the list it makes at run time of what it listens to.
        for more in re.findall(r"\btopics\.(?:push|extend)\((.*?)\);", code, re.S):
            found |= {topic_of[one] for one in re.findall(r"\b(\w+)::TOPIC\.to_owned\(\)", more) if one in topic_of}
        # And everybody memory has a page of, by the folder those topics stand in.
        if re.search(r"\bread_dir\([^;]*\bPEOPLE_TOPICS\b", code):
            found.add(PEOPLE)
    return found


def places(files, topic_of):
    """{topic: the files of a program that name it to read it}, `files` being {its path: its code}."""
    found = collections.defaultdict(set)
    for path, code in files.items():
        code = re.sub(r"\b(?:publisher\w*|publishers|subscribers)\(\s*&?(?:\w+::)*\w+::TOPIC\b", "", code)
        for kind in re.findall(r"\b(\w+)::TOPIC\b", code):
            if kind in topic_of:
                found[topic_of[kind]].add(path)
    return found


def alone_says(said):
    """{program: the topics that it says and no other program does}: only its own word is no second way."""
    return {program: topics - set().union(*(other for name, other in said.items() if name != program)) for program, topics in said.items()}


def ends(repo, saved):
    """({program: the topics it reads}, {program: those of them that it alone says}, the programs that can't be looked at:
    they have no crate of their own name, {program: {topic: the files that read it}}), from the code."""
    by = pages()
    manifest = json.loads((repo / "os/deploy/package-binaries.json").read_text())
    homes = by.crates(repo)
    names = manifest["core"] + manifest["optional"]
    programs = {name: Package(name, homes[name]) for name in names if name in homes}
    scan = by.scan(repo, saved)
    topics = by.product_scan(scan, programs)
    links = by.Ends(repo, by.design(repo), topics, homes, programs)
    says = lambda program: {t for t in links.of(program, "publish") if program in links.at(t, "publish")[0]}
    # Whoever only names a topic's type may have it from the world: listening is what counts.
    listens = lambda program: {topic for topic, ends in topics.items() if program in ends.get("read", {})}
    files = lambda folder: {str(path.relative_to(folder)): TESTS.sub("", path.read_text()) for path in sorted(folder.rglob("*.rs"))
                            if "test" not in str(path.relative_to(folder))}
    whole = lambda folder: "\n".join(files(folder).values())
    topic_of = of_types(whole(repo / "os/crates/msgs/src"))
    helpers = {}
    for topic, uses in scan.items():
        for place in {place for places in uses.get("read", {}).values() for place in places}:
            found = re.match(r"(crates/([\w-]+)/src/(\w+)\.rs):(\d+)", place)
            code = (repo / "os" / found[1]).read_text() if found and found[1] != COMPARES else ""
            for name in helpers_at(code, int(found[4])) if code else ():
                if topic_of.get(name) == topic:
                    name += "::" + asked_at(code, int(found[4]))
                helpers.setdefault((found[2].replace("-", "_"), found[3], name), set()).add(topic)
    shared = {(path.parts[-3], path.stem): path.read_text() for path in sorted((repo / "os/crates").glob("*/src/*.rs")) if "::topic(" in path.read_text()}
    by_part = by_a_name(whole(repo / "os/crates/msgs/src"), shared)
    read, at = {}, {}
    for program in programs:
        by_file = files(homes[program] / "src")
        parts, at[program] = list(by_file.values()), places(by_file, topic_of)
        code = "\n".join(parts)
        others = {key: found for key, found in helpers.items() if key[0] != homes[program].name.replace("-", "_")}
        read[program] = listens(program) | (by_lists(code, topic_of) | by_own_functions(parts, topic_of)) & set(topics) | by_helpers(code, others) | named_to(code, by_part) & set(topics)
    alone = alone_says({program: says(program) for program in programs})
    own = {program: read[program] & alone[program] for program in programs}
    return read, own, [name for name in names if name not in homes], at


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
            why.append(f"inputs.tsv line {number}: the kind is open, kept or back, or beside for {' and '.join(MINDS)}")
        elif (parts[0], parts[1]) in rows:
            why.append(f"inputs.tsv line {number}: {parts[0]} has {parts[1]} already")
        else:
            rows[parts[0], parts[1]] = (parts[2], parts[3])
    return rows, why


def from_world(topic):
    return topic.startswith("world/")


def problems(read, own, rows, at=None):
    why = []
    for program in sorted(set(read) - {WORLD}):
        for topic in sorted(t for t in read[program] if not from_world(t)):
            kind = rows.get((program, topic), (None,))[0]
            if topic in read[WORLD]:
                if kind not in ("open", "kept", "back") and topic not in own[program]:
                    why.append(f"{program} takes {topic} from its source, and pai-world reads it too: take it from world/state")
            elif kind != "beside" and program in MINDS:
                why.append(f"{program} takes {topic}, which pai-world doesn't read: say in inputs.tsv where it belongs, as `beside`")
    for (program, topic), (kind, words) in sorted(rows.items()):
        readers = (at or {}).get(program, {}).get(topic, ())
        missing = [path for path in sorted(readers) if f"`{path}`" not in words]
        if kind == "back" and len(readers) > 1 and missing:
            why.append(f"inputs.tsv: {program} reads {topic} in {len(readers)} files, and its way back doesn't name {', '.join(missing)}: "
                       "does the world come first there too?")
        if kind == "back" and at is not None and not readers and not re.search(r"`[\w/]+\.rs`", words):
            why.append(f"inputs.tsv: nobody found who reads {topic} in {program}: name the files that do, each with the world first")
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
           "goes round it. A topic is **taken twice** when `pai-world` reads it too, and it isn't the program's own word alone. "
           "That alone doesn't say that all of it is in `world/state`: what is still missing there stands beside it.", "",
           "A new one that is taken twice turns the check red (`inputs.py --check`), and so does a line of "
           f"[`inputs.tsv`](../../{LIST}) whose topic isn't read any more. Whoever does need one more says there why.", ""]
    of = collections.defaultdict(lambda: collections.defaultdict(lambda: collections.defaultdict(list)))
    count = collections.Counter()
    for (program, topic), (kind, words) in sorted(rows.items()):
        of[kind][words][program].append(topic)
        count[program, kind] += 1
    programs = sorted((p for p in read if p != WORLD and read[p]), key=lambda p: (-count[p, "open"], -count[p, "kept"] - count[p, "back"], p))
    lines = [(f"`{p}`", str(len(read[p])), "yes" if any(map(from_world, read[p])) else "–", str(count[p, "open"]), str(count[p, "back"]), str(count[p, "kept"]))
             for p in programs]
    whole = lambda kind: str(sum(count[p, kind] for p in programs))
    lines.append(("**all**", "", "", f"**{whole('open')}**", f"**{whole('back')}**", f"**{whole('kept')}**"))
    out += table(("Program", "Topics it reads", "Reads the world", "Taken twice, to be mended", "Only as the way back", "Taken twice on purpose"), lines)
    if unseen:
        out += ["Not looked at, as they have no crate of their own name: " + ", ".join(f"`{name}`" for name in unseen) + ".", ""]
    for title, kind, column in (("Taken twice, to be mended", "open", "What becomes of it"),
                                ("The way back: the world comes first, and this only while it is silent or late", "back", "What comes first"),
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
    read, own, unseen, at = ends(repo, args.scan)
    rows, why = listed((repo / LIST).read_text())
    why += problems(read, own, rows, at)
    if not why:
        text = page(read, rows, unseen, pages().table)
        if not args.check:
            (repo / PAGE).write_text(text)
        elif not (repo / PAGE).is_file() or (repo / PAGE).read_text() != text:
            why.append(f"{PAGE} is an old one: run os/tools/program-pages/inputs.py")
    kinds = collections.Counter(kind for kind, _ in rows.values())
    print("\n".join(why) if why else f"inputs: {len(read)} programs, taken twice {kinds['open']} to be mended, {kinds['back']} as the way back and {kinds['kept']} on purpose")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
