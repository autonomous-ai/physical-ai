#!/usr/bin/env python3
"""The short page of each program (os/docs/programs/pai-NAME.md): the facts block of each, made from the code.

    pages.py            writes every page's facts block and the index; a page that is missing begins as a skeleton
    pages.py --check    writes nothing; exits 1 and says why when a page no longer fits the code

A page has two kinds of lines. Between `<!-- facts -->` and `<!-- /facts -->` this script writes: the topics and asks
in and out (the no-orphans scan of the code, held against brain-v3-design's reading of the design), the crate, its unit, its tests, the
scenes that check what it says, and the judgments the rules register holds for it. Everything else is written by hand: what
it owns, what it never does, its rules to go, how to run it alone, where to start reading. --check also holds the
hand-written part to the code: each `os/…` path named is there, and each rule named under "Rules to go" is still in its crate.

The programs are those of brain-v3.md's table whose crate is in this checkout. pai-policy and pai-choice are leaving.
"""
import argparse
import fnmatch
import importlib.util
import json
import pathlib
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
PAGES = "os/docs/programs"
LEAVING = {"pai-policy", "pai-choice"}
BEGIN, END = "<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->", "<!-- /facts -->"
BY_HAND = ("What it owns", "What it never does", "Rules to go", "Run it alone", "Start reading here")
TODO = "TO WRITE"
TEST = re.compile(r"^\s*#\[(?:tokio::)?test\b", re.M)


def design(repo):
    spec = importlib.util.spec_from_file_location("brain_design", REPO / "os/tools/brain-v3-design/brain_design.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.design(str(repo))


def scan(repo, saved):
    """{name: {publish|read|serve|call|mention: {program: [where]}}}, from the no-orphans scan of the Rust code."""
    if saved:
        return json.loads(saved.read_text())["names"]
    with tempfile.TemporaryDirectory() as folder:
        out = pathlib.Path(folder) / "names.json"
        subprocess.run([sys.executable, "-B", "-I", str(REPO / "os/tools/no-orphans/orphans.py"), "--root", str(repo / "os"),
                        "--json", str(out)], check=True, stdout=subprocess.DEVNULL)
        return json.loads(out.read_text())["names"]


def crates(repo):
    """{program: crate folder}, from each crate's own name."""
    found = {}
    for toml in sorted((repo / "os/crates").glob("*/Cargo.toml")):
        name = re.search(r'^name\s*=\s*"(pai-[a-z0-9-]+)"', toml.read_text(), re.M)
        if name:
            found[name[1]] = toml.parent
    return found


def cell(text):
    return text.replace("|", "\\|")


def table(head, rows):
    if not rows:
        return []
    return [f"| {' | '.join(head)} |", "|" + "---|" * len(head)] + [f"| {' | '.join(map(cell, row))} |" for row in rows] + [""]


def programs_named(names):
    return ", ".join(f"`{n}`" for n in sorted(names))


CONST = re.compile(r'^(\s*)pub(?:\([a-z]+\))? const ([A-Z_]+)\s*:\s*&(?:\'static )?str\s*=\s*"([a-z][a-z0-9_]*(?:/[a-z0-9_]+)+)"', re.M)
IMPL = re.compile(r"^impl(?:<[^>]*>)?\s+(?:\w+\s+for\s+)?([A-Z]\w*)", re.M)


def code_of(folder):
    """A folder's Rust with neither its tests nor its comments."""
    out = []
    for path in sorted(folder.rglob("*.rs")):
        if "tests" not in path.parts and path.stem != "tests" and not path.stem.endswith("_test"):
            text = path.read_text(errors="replace").split("#[cfg(test)]\nmod ")[0]
            out.append(re.sub(r"^\s*//.*$", "", text, flags=re.M))
    return "\n".join(out)


def shared_names(repo):
    """{topic or ask: patterns by which code uses it through pai-msgs}: `Type::TOPIC`, or `module::SERVICE`."""
    found = {}
    for path in sorted((repo / "os/crates/msgs/src").glob("*.rs")):
        text = path.read_text()
        for const in CONST.finditer(text):
            owner = IMPL.findall(text[:const.start()])[-1:] if const[1] else [path.stem]
            for name in owner:
                # a module's constant by its path; a type's by its constant or by the type taken from pai_msgs
                use = rf"\b{name}::(?:\{{[^}}]*)?\b{const[2]}\b" + ("" if const[1] else rf"|\buse pai_msgs::[^;]*\b{name}\b")
                if const[1]:
                    use += rf"|\bpai_msgs::(?:\{{[^;]*)?\b{name}\b"
                found.setdefault(const[3], []).append(use)
    return {name: re.compile("|".join(uses)) for name, uses in found.items()}


class Ends:
    """Who is at each end of each topic and ask: from the code (the no-orphans scan), held against the design's tables.

    A program is at an end when its code makes that call. The scan can't follow every call (a subscription made from a
    table, a message sent by a library), so an end the design names also counts when the program's own code names the
    topic, or when a library it links makes the call. An end only the design names is kept apart, and shown as that:
    the contract's word when the topic has a row there, else the table of programs'."""

    def __init__(self, repo, data, names, homes):
        self.names, self.homes = names, homes
        self.links = {}
        for a, b, items in (("publish", "read", data["topics"]), ("serve", "call", data["services"])):
            keys = ("w", "r") if a == "publish" else ("p", "c")
            for name, item in items.items():
                for link in item["links"] + item.get("providers", []):
                    if item["contract"] and item["shape"] and link["from"] == ["table"] and link["flag"] != "awaited":
                        continue
                    for kind, key in zip((a, b), keys):
                        if link.get(key):
                            self.links.setdefault((name, kind), set()).add((link[key], link["flag"]))
        self.uses = {}
        for program, home in homes.items():
            # what only its tests link is no part of the program
            text = re.sub(r"^\[dev-dependencies\]\n(?:(?!\[).*\n?)*", "", (home / "Cargo.toml").read_text(), flags=re.M)
            folders = [(home / path).resolve() for path in re.findall(r'path\s*=\s*"(\.\./[\w-]+)"', text)]
            self.uses[program] = {name for name, other in homes.items() if other.resolve() in folders}
        self.shared, self.code = shared_names(repo), {}
        self.programs = set(data["programs"]) | {p for p in homes if (repo / f"os/deploy/product/{p}.service").is_file()}
        # a library that one program alone links is that program's code; one that many link says nothing of each
        linked = {lib: [p for p, uses in self.uses.items() if lib in uses] for lib in homes if lib not in self.programs}
        self.owned = {lib: by[0] for lib, by in linked.items() if len(by) == 1 and by[0] in self.programs}

    def names_it(self, program, name):
        if program not in self.homes:
            return False
        if program not in self.code:
            self.code[program] = code_of(self.homes[program])
        text = self.code[program]
        return f'"{name}"' in text or (name in self.shared and bool(self.shared[name].search(text)))

    def at(self, name, kind):
        """(in the code, by the design alone, not yet) at this end of `name`."""
        code = {}
        for named, kinds in self.names.items():  # a name built in code is a pattern: `*/audio`
            if named == name or ("*" in named and fnmatch.fnmatchcase(name, named)):
                for sort, programs in kinds.items():
                    code.setdefault(sort, {}).update(programs)
        seen = {p for p in code.get(kind, {}) if p in self.programs}
        seen |= {self.owned[lib] for lib in code.get(kind, {}) if lib in self.owned}
        later, alone = set(), set()
        for program, flag in self.links.get((name, kind), ()):
            by_library = any(library in self.uses.get(program, ()) for library in code.get(kind, {}))
            if program in seen or by_library or (flag != "awaited" and self.names_it(program, name)):
                seen.add(program)
            elif flag == "awaited":
                later.add(program)
            elif program not in LEAVING:
                alone.add(program)
        return seen, alone - seen, later - seen - alone

    def of(self, program, kind):
        named = {n for n, kinds in self.names.items() if "*" not in n and program in kinds.get(kind, {})}
        own = {program} | {lib for lib, owner in self.owned.items() if owner == program}
        named |= {n for n, kinds in self.names.items() if "*" not in n and own & set(kinds.get(kind, {}))}
        named |= {n for (n, k), links in self.links.items() if k == kind and any(p == program for p, _ in links)}
        return sorted(named)


def ends(found, program, nobody):
    seen, alone, later = (part - {program} for part in found)
    parts = [programs_named(seen)] if seen else []
    parts += [f"by the design, not seen in the code: {programs_named(alone)}"] if alone else []
    parts += [f"not yet: {programs_named(later)}"] if later else []
    return "; ".join(parts) or nobody


def rows_of(links, topics, program, kind, other, nobody):
    rows = []
    for name in links.of(program, kind):
        seen, alone, _ = links.at(name, kind)
        mark = "" if program in seen else " (the design's; not seen in the code)" if program in alone else " (not yet)"
        what = [] if topics is None else [((topics.get(name) or {}).get("kind") or "").split(";")[0].strip() or "–"]
        rows.append((f"`{name}`{mark}", *what, ends(links.at(name, other), program, nobody)))
    return rows


def tests(crate, repo):
    """Where the program's tests are. Not how many: a count would be out of date with every pull request."""
    has = {p.relative_to(crate) for p in crate.rglob("*.rs") if TEST.search(p.read_text(errors="replace"))}
    own = sorted(p for p in has if p.parts[0] == "tests")
    where = crate.relative_to(repo)
    said = ["beside the code"] if len(has) > len(own) else []
    if len(own) > 4:
        said.append(f"in `{where}/tests`")
    elif own:
        said.append("in " + ", ".join(f"`{where / p}`" for p in own))
    return " and ".join(said) or "none"


def scenes(repo, writes):
    """The scenes whose own check reads a topic this program writes: check.py's `scene_NAME` functions."""
    text = (repo / "os/tools/brain-v3-acceptance/check.py").read_text()
    found = []
    for part in re.split(r"^def ", text, flags=re.M)[1:]:
        name = re.match(r"scene_(\w+)\(", part)
        if name and any(f'"{topic}"' in part for topic in writes):
            scene = name[1].replace("_", "-")
            if (repo / f"os/crates/sim/scenes/{scene}.scene").is_file():
                found.append(scene)
    return sorted(found)


def judgments(repo, crate):
    path = repo / f"os/tools/rules-check/register/{crate.name}.tsv"
    if not path.is_file():
        return []
    rows = [line.split("\t") for line in path.read_text().splitlines() if line.strip() and not line.startswith("#")]
    return [(f"`{at}`", why) for at, kind, why in rows if kind == "judgment"]


def facts(repo, data, links, program, crate):
    topics = data["topics"]
    out = [BEGIN, "", "## What it reads", ""]
    reads = rows_of(links, topics, program, "read", "publish", "–")
    out += table(("Topic", "Kind", "Written by"), reads) or ["No topic.", ""]
    hardware = data["programs"][program]
    if hardware["hw_in"]:
        out += ["From the hardware: " + "; ".join(hardware["hw_in"]) + ".", ""]
    out += ["## What it writes", ""]
    writes = rows_of(links, topics, program, "publish", "read", "no program")
    out += table(("Topic", "Kind", "Read by"), writes) or ["No topic.", ""]
    if hardware["hw_out"]:
        out += ["To the hardware: " + "; ".join(hardware["hw_out"]) + ".", ""]
    served = rows_of(links, None, program, "serve", "call", "no program")
    asked = rows_of(links, None, program, "call", "serve", "–")
    if served or asked:
        out += ["## Asks", ""]
        out += table(("It answers", "Asked by"), served)
        out += table(("It asks", "Answered by"), asked)
    where = crate.relative_to(repo)
    out += ["## Its code and tests", "", f"- **Code:** `{where}`"]
    units = [u for u in (repo / f"os/deploy/product/{program}.service", crate / f"{program}.service") if u.is_file()]
    out += [f"- **On a lamp:** `{u.relative_to(repo)}`" for u in units[:1]] or ["- **On a lamp:** no unit of its own"]
    out += [f"- **Tests:** {tests(crate, repo)}"]
    out += [f"- **Run them,** from `os/`: `cargo test --locked -p {program}`"]
    named = scenes(repo, {row[0].split("`")[1] for row in writes})
    out += ["- **Scenes that check a topic it writes:** " + (", ".join(f"`{s}`" for s in named) if named else "none")]
    marked = judgments(repo, crate)
    if marked:
        out += ["", "## Judgments in the register", ""] + table(("Rule", "Why it is one"), marked)[:-1]
    return "\n".join(out + ["", END])


def skeleton(program, role, block):
    hand = {name: f"## {name}\n\n{TODO}\n" for name in BY_HAND}
    return "\n".join([f"# `{program}`: {role}\n", hand["What it owns"], hand["What it never does"], block + "\n",
                      hand["Rules to go"], hand["Run it alone"], hand["Start reading here"]])


def section(text, name):
    found = re.search(rf"^## {re.escape(name)}\n(.*?)(?=^## |^<!-- |\Z)", text, re.M | re.S)
    return found[1].strip() if found else ""


def by_hand_problems(repo, program, crate, text):
    why = [f"{program}: \"{name}\" is not written" for name in BY_HAND if section(text, name) in ("", TODO)]
    hand = text.split(BEGIN)[0] + text.split(END)[-1]
    for path in sorted(set(re.findall(r"`(os/[\w./-]+?)(?::\d+)?`", hand))):
        if not (repo / path).exists():
            why.append(f"{program}: names {path}, which isn't there")
    code = "\n".join(p.read_text(errors="replace") for p in crate.rglob("*.rs"))
    for rule in sorted(set(re.findall(r"`([A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+)`", section(text, "Rules to go")))):
        if not re.search(rf"\b{rule}\b", code):
            why.append(f"{program}: \"Rules to go\" names {rule}, which has gone from its crate: take the row out")
    return why


def index(shown):
    lines = ["# The programs, one short page each", "",
             "## First, watch a lamp think", "",
             "From a checkout, on your own computer:", "",
             "```sh", "pai monitor lamp-XXXX", "```", "",
             "It opens Robot Monitor, one page. The last 10 minutes are a strip across the top, a cell for each step of the lamp's thought, "
             "and one moment is open below it, whole: what it had, what it made of it, and what came of it. It installs nothing on the "
             "lamp. It shows the camera and the words heard and said, so use it only on a lamp you may watch that closely. How it reaches "
             "the lamp, and how a shared lamp is taken in turns: [monitor](../../../monitor/README.md).", "",
             "## The pages", "",
             "What a new owner of a program reads first. How they work together is [brain-v3.md](../brain-v3.md), the messages are "
             "[brain-v3-contract.md](../brain-v3-contract.md), who owns which is [brain-v3-owners.md](../brain-v3-owners.md), and the rules "
             "for changing any of them are [design-rules.md](../design-rules.md).", "",
             "The facts on each page are made by `os/tools/program-pages/pages.py`. After a change to a program's topics or tests, run "
             "it; `--check` says which page no longer fits the code. In the tables, \"by the design, not seen in the code\" is an end that the "
             "design names and no code was found for, \"not yet\" is one the design itself says is still to come, and a – under Kind means "
             "the contract has no row for the topic.", "",
             "To run one program alone on the virtual lamp: `os/tools/program-pages/alone.sh pai-NAME`. Each page says what to look for. Run one at a time. A tap that says \"no publisher is alive\" only means that nothing was said for a few seconds.", ""]
    return "\n".join(lines + table(("Program", "What it does"), [(f"[`{p}`]({p}.md)", role) for p, role in shown]))


def main(argv=None):
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--repo", type=pathlib.Path, default=REPO)
    ask.add_argument("--scan", type=pathlib.Path, help="no-orphans' --json output for this checkout, to save its 45 s")
    args = ask.parse_args(argv)
    repo = args.repo.resolve()
    data, homes = design(repo), crates(repo)
    links = Ends(repo, data, scan(repo, args.scan), homes)
    folder, why, shown = repo / PAGES, [], []
    for program, about in data["programs"].items():
        if program in LEAVING or program not in homes:
            continue
        role = re.sub(r"\]\((?!http)", "](../", about["role"])
        plain = re.sub(r"\s*\((?:\[[^\]]*\]\([^)]*\)[;, ]*[\d.]*)+\)", "", about["role"])
        shown.append((program, role))
        page = folder / f"{program}.md"
        block = facts(repo, data, links, program, homes[program])
        text = page.read_text() if page.is_file() else None
        if text is None:
            new = skeleton(program, plain, block)
        elif text.count(BEGIN) != 1 or text.count(END) != 1:
            why.append(f"{program}: the page has lost its facts marks")
            continue
        else:
            new = text.split(BEGIN)[0] + block + text.split(END)[1]
        if args.check:
            if new != text:
                why.append(f"{program}: the facts no longer fit the code" if text else f"{program}: has no page")
        else:
            folder.mkdir(parents=True, exist_ok=True)
            page.write_text(new)
        why += by_hand_problems(repo, program, homes[program], new)
    front = folder / "README.md"
    if args.check:
        if not front.is_file() or front.read_text() != index(shown):
            why.append("README.md: the index no longer fits the programs")
    else:
        front.write_text(index(shown))
    print("\n".join(why) if why else f"program pages: {len(shown)} fit the code")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
