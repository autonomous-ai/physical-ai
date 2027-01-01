#!/usr/bin/env python3
"""The short page of each program (os/docs/programs/pai-NAME.md): the facts block of each, made from the code.

    pages.py            writes every page's facts block, the index and the bus's list (os/docs/topics.md); a page that is
                        missing begins as a skeleton
    pages.py --check    writes nothing; exits 1 and says why when a page no longer fits the code

A page has two kinds of lines. Between `<!-- facts -->` and `<!-- /facts -->` this script writes: the topics and asks
in and out (the no-orphans scan of the code, held against brain-v3-design's reading of the design), the crate, its unit, its tests, the
scenes that check what it says, and the judgments the rules register holds for it. Everything else is written by hand: what
it owns, what it never does, its rules to go, how to run it alone, where to start reading. --check also holds the
hand-written part to the code: each `os/…` path named is there, and each rule named under "Rules to go" is still in its crate.

The package manifest selects the programs. Cargo identifies each binary's package and entry point.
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
from typing import NamedTuple

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
PAGES = "os/docs/programs"
TOPICS, WORDS = "os/docs/topics.md", "os/tools/program-pages/topics.tsv"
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


class Program(NamedTuple):
    package: str
    crate: pathlib.Path
    entry: pathlib.Path

    def options(self):
        return "--lib" if self.package in LIB_TESTS else FOCUS.get(self.package, "")

    def command(self):
        """One local check per program. Keep cross-device and installation suites separate."""
        return f"cargo test --locked -p {self.package} {self.options()}".rstrip()


LIB_TESTS = {
    "pai-schedule", "pai-records", "pai-world", "pai-posture", "pai-attention",
    "pai-selftest", "pai-settings", "pai-services", "lamp-bridge", "pai-seen", "pai-npu",
    "pai-gate", "pai-light", "pai-act", "pai-stop", "pai-setup",
}
FOCUS = {
    "pai-apps": "--test it manage::",
    "pai-bus": "--test it cli::",
    "pai-cloud": "--lib onboarding_page::",
    "pai-control": "--lib agent_tasks::",
    "pai-keeper": "--lib keep::",
    "pai-memory": "--lib server::",
    "pai-mind": "--test call",
    "pai-play": "--test inactive",
    "pai-skills": "--bin pai-skills",
    "pai-tasks": "--lib bus_tasks::",
    "pai-thought": "--bin pai-thought",
    "pai-update": "--bin lamp-update",
}


def inventory(repo):
    """Include helpers without units. A Cargo package may produce several different programs."""
    manifest = json.loads((repo / "os/deploy/package-binaries.json").read_text())
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=repo / "os"))
    targets = {t["name"]: (p, t) for p in metadata["packages"] for t in p["targets"] if "bin" in t["kind"]}
    programs = {}
    for name in manifest["core"] + manifest["optional"]:
        package, target = targets[name]
        binary = Program(package["name"], pathlib.Path(package["manifest_path"]).parent, pathlib.Path(target["src_path"]))
        # A stale integration-test or binary name should fail --check before anyone copies the command.
        options = binary.options().split()
        if options:
            kind = options[0].removeprefix("--")
            if not any(kind in t["kind"] and (kind == "lib" or options[1] == t["name"]) for t in package["targets"]):
                raise ValueError(f"{name}: no Cargo target for {binary.command()}")
        programs[name] = binary
    return programs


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


def task_services(source):
    """Expand the operation groups in the private bind loop, including conditional ones."""
    loop = re.search(r'for &op in (.*?)\n\s*\{\s*let server = service::Server::bind_private', source, re.S)
    if not loop:
        raise ValueError("review the service bind loop in tasks/src/runtime/bus_tasks.rs")
    constants = dict(re.findall(r"^const (\w+): [^=]+ = ([^;]+);", source, re.M))
    values = re.sub(r"\b[A-Z_]+\b", lambda m: constants[m[0]], loop[1])
    return {"tasks/" + op for op in re.findall(r'"([a-z_]+)"', values)}


def product_scan(scan, programs):
    """Keep direction and ownership at the point of use, including indirect Rust calls.

    The general scan also sees test fixtures and cannot follow values passed through a struct
    or a local helper. Resolve those here, before computing either side of a table.
    """
    names = {}
    owners = {target.package: name for name, target in programs.items() if name != "pai-body-worker"}
    owners.update({"pai-volume": "pai-sound", "pai-ring-loop": "pai-light"})

    def add(program, kind, topics):
        for topic in topics.split():
            if program in programs:
                names.setdefault(topic, {}).setdefault(kind, {})[program] = True

    for name, kinds in scan.items():
        for kind in ("publish", "read", "serve", "call"):
            for package in kinds.get(kind, {}):
                if package in owners and name != "tasks/*":
                    add(owners[package], kind, name)

    # hear/src/ear.rs (from() subscribes), name.service, ipc/src/near.rs.
    for topic in "call/pause call/verdict gate/senses speaker/played stop/heard".split():
        names.get(topic, {}).get("publish", {}).pop("pai-hear", None)
    names.get("hearing/line", {}).get("read", {}).pop("pai-hear", None)
    names.get("*/audio", {}).get("read", {}).pop("pai-name", None)
    for program in ("pai-name", "pai-hear"):
        add(program, "read", "mic2/audio")
    # Resolve calls made inside shared wrappers, at their call sites. The general
    # scanner deliberately ignores topic names without a slash, including diagnostics.
    wrappers = {
        "Near::follow(": ("read", "relay/near"),
        "act_ends::subscribe(": ("read", "act/progress"),
        "eyes_who::ask(": ("call", "eyes/who"),
        "eyes_who::wait(": ("call", "eyes/known"),
        "eyes_who::photo(": ("call", "eyes/photo"),
        "SAY_ACTION": ("call", "speak/say"),
    }
    for program, target in programs.items():
        if program == "pai-body-worker":
            continue  # the public bus belongs to the supervisor in the same package
        source = code_of(target.crate / "src")
        for use, (kind, topic) in wrappers.items():
            if use in source and not (use == "SAY_ACTION" and program == "pai-speak"):
                add(program, kind, topic)
        if "Diagnostic::TOPIC" in source and program != "pai-selftest":
            add(program, "publish", "diagnostics")
        if "person_topic(" in source and program != "pai-memory":
            add(program, "read", "memory/people/<person>")

    add("pai-hear", "publish", "hearing/turn")
    add("pai-hear", "call", "ears/somebody voices/whose")

    # control/src/main.rs binds just SkillsWaiting at this call, not the other
    # variables also called "topic" in separate scopes.
    for topic in ("agent/step", "camera/image", "tasks/status"):
        names.get(topic, {}).get("publish", {}).pop("pai-control", None)

    # sdk/bridge is outside the OS scanner. The feeds also forward client-selected names.
    add("pai-bridge", "read", "agent/step camera/image gate/muted gate/hold hearing/turn room/state world/state "
        "act/now act/progress light/state voice/state voice/now voice/heard voice/said voice/line")
    add("pai-bridge", "publish", "light/command")
    add("pai-bridge", "call", "act/ask")
    add("pai-bus", "read", "logs")
    add("pai-cloud", "call", "tasks/app_engine_default tasks/app_engine_default_state")
    add("pai-schedule", "call", "act/ask")

    # IPC ActEnds::on and its readers (ipc/src/act_ends.rs).
    for part in ("act", "body", "light", "schedule", "skills", "sound", "speak", "tasks"):
        add(f"pai-{part}", "publish", f"act/progress act/holds/{part}")
        add("pai-act", "read", f"act/progress act/holds/{part}")
    # mind/src/moment.rs uses Holds directly. Readers of progress need not read all the held lists.
    add("pai-mind", "publish", "act/holds/mind")
    add("pai-act", "read", "act/holds/mind")
    add("pai-mind", "read", "act/progress act/holds/tasks")
    add("pai-thought", "read", "act/progress")

    # Private endpoints bound through service tables / typed clients.
    add("pai-memory", "serve", "memory/person memory/page memory/routines memory/note memory/record memory/night")
    add("pai-memory", "publish", "memory/today memory/week memory/rules memory/people/<person>")
    add("pai-learn", "call", "memory/night memory/page")
    add("pai-act", "call", "memory/note memory/record")
    add("pai-tasks", "call", "memory/routines")
    add("pai-thought", "call", "memory/remember search/ask")
    add("pai-thought", "serve", "thought/found")
    add("pai-mind", "call", "thought/found")
    add("pai-eyes", "serve", "camera/glimpse")
    for program in ("pai-mind", "pai-thought"):
        add(program, "call", "memory/record memory/page camera/glimpse")

    if "pai-tasks" in programs:
        bindings = programs["pai-tasks"].crate / "src/runtime/bus_tasks.rs"
        for name in task_services(bindings.read_text()):
            add("pai-tasks", "serve", name)
    add("pai-control", "call", "tasks/status tasks/targets tasks/ask_person tasks/asked")
    add("pai-act", "call", "tasks/status tasks/tasks_now tasks/get_task tasks/stop tasks/targets "
        "tasks/remote_default tasks/remote_default_clear tasks/sign_in_start tasks/sign_in_state "
        "tasks/sign_in_confirm tasks/answer_ask")
    # health/src/serve.rs constructs publishers with Out::new. selftest/src/head.rs reads diagnostics.
    for reader in ("pai-health", "pai-selftest"):
        add(reader, "read", "diagnostics")
    add("pai-health", "publish", "board/state board/heat robot/health robot/online")
    return names


class Ends:
    """Who is at each end of each topic and ask: from the code (the no-orphans scan), held against the design's tables.

    A program is at an end when its code makes that call. The scan can't follow every call (a subscription made from a
    table, a message sent by a library), so an end the design names also counts when the program's own code names the
    topic, or when a library it links makes the call. An end only the design names is kept apart from
    the endpoints printed on the program pages."""

    def __init__(self, repo, data, names, homes, programs=None):
        self.names, self.homes = names, homes
        self.links = {}
        for a, b, items in (("publish", "read", data["topics"]), ("serve", "call", data["services"])):
            keys = ("w", "r") if a == "publish" else ("p", "c")
            for name, item in items.items():
                for link in item["links"] + item.get("providers", []):
                    if item["contract"] and item["shape"] and link["from"] == ["table"] and link["flag"] != "awaited":
                        continue
                    for kind, key in zip((a, b), keys):
                        if link.get(key) and (programs is None or link[key] in programs):
                            self.links.setdefault((name, kind), set()).add((link[key], link["flag"]))
        self.uses = {}
        for program, home in homes.items():
            # what only its tests link is no part of the program
            text = re.sub(r"^\[dev-dependencies\]\n(?:(?!\[).*\n?)*", "", (home / "Cargo.toml").read_text(), flags=re.M)
            folders = [(home / path).resolve() for path in re.findall(r'path\s*=\s*"(\.\./[\w-]+)"', text)]
            self.uses[program] = {name for name, other in homes.items() if other.resolve() in folders}
        self.shared, self.code = shared_names(repo), {}
        self.programs = set(programs if programs is not None else data["programs"])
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
            if not named.strip("*/"):
                continue  # built whole from what it's given: that says nothing of any one topic
            if named == name or ("*" in named and fnmatch.fnmatchcase(name, named)):
                for sort, programs in kinds.items():
                    code.setdefault(sort, {}).update(programs)
        seen = {p for p in code.get(kind, {}) if p in self.programs}
        seen |= {self.owned[lib] for lib in code.get(kind, {}) if lib in self.owned}
        later, alone = set(), set()
        for program, flag in self.links.get((name, kind), ()):
            # A service name mentioned in the old topic table (e.g. mind/moment)
            # does not also establish a subscription.
            if kind in ("read", "publish") and (code.get("call") or code.get("serve")):
                continue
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


def rows_of(links, topics, program, kind, other, nobody):
    """Only print endpoints backed by code. A planned or retired peer cannot receive a call."""
    rows = []
    for name in links.of(program, kind):
        seen, _, _ = links.at(name, kind)
        if program not in seen:
            continue
        peers, _, _ = links.at(name, other)
        what = [] if topics is None else [((topics.get(name) or {}).get("kind") or "").split(";")[0].strip() or "–"]
        rows.append((f"`{name}`", *what, programs_named(peers) or nobody))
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


def facts(repo, data, links, program, binary):
    crate = binary.crate
    topics = data["topics"]
    out = [BEGIN, "", "## What it reads", ""]
    reads = rows_of(links, topics, program, "read", "publish", "–")
    out += table(("Topic", "Kind", "Written by"), reads) or ["No fixed topic.", ""]
    hardware = data["programs"].get(program, {"hw_in": [], "hw_out": []})
    if hardware["hw_in"]:
        out += ["From the hardware: " + "; ".join(hardware["hw_in"]) + ".", ""]
    out += ["## What it writes", ""]
    writes = rows_of(links, topics, program, "publish", "read", "–")
    out += table(("Topic", "Kind", "Read by"), writes) or ["No fixed topic.", ""]
    if hardware["hw_out"]:
        out += ["To the hardware: " + "; ".join(hardware["hw_out"]) + ".", ""]
    served = rows_of(links, None, program, "serve", "call", "–")
    asked = rows_of(links, None, program, "call", "serve", "–")
    out += ["## Services and actions", ""]
    out += table(("It answers", "Asked by"), served) or ["No fixed bus service or action provided.", ""]
    out += table(("It asks", "Answered by"), asked) or ["No fixed bus service or action called.", ""]
    entry = binary.entry.relative_to(repo)
    out += ["## Its code and tests", "", f"- Start in [`{entry}`](../../../{entry})."]
    units = [u for u in (repo / f"os/deploy/product/{program}.service", crate / f"{program}.service") if u.is_file()]
    out += [f"- **On a lamp:** `{u.relative_to(repo)}`" for u in units[:1]] or ["- **On a lamp:** no unit of its own"]
    out += [f"- **Tests:** {tests(crate, repo)}"]
    out += [f"- From `os/` run `{binary.command()}`."]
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
    why = [f"{program}: \"{name}\" is not written" for name in BY_HAND
           if (name != "Rules to go" or "## Rules to go" in text) and section(text, name) in ("", TODO)]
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
    rows = "\n".join(table(("Program", "One job", "Check from `os/`"), shown))
    return f"""# Lamp programs

Follow a spoken exchange through [sound](pai-sound.md) → [hearing](pai-hear.md) → [mind](pai-mind.md) → [speech](pai-speak.md) → [sound](pai-sound.md).
[Gate](pai-gate.md) controls permission to listen or speak. See the [Software V3 voice path](../voice-path.md) for the services behind older `pai-voice` instructions.

The [package manifest](../../deploy/package-binaries.json) lists these core and optional programs, including helpers.
Run each check from `os/` in a checkout with the pinned models. Some commands target one module or integration test.
The body supervisor and worker share a package.

{rows}
## Reading a page

The tables show named bus endpoints in the code. The text covers local devices, files, pipes and sockets.
A dash under Kind means the [contract](../brain-v3-contract.md) gives no kind for that topic.
A dash under a peer means the scan found no matching packaged endpoint.
A program can read its own state. Some endpoints are available only in optional modes or through the developer kit.

For context see the [design](../brain-v3.md), [owners](../brain-v3-owners.md) and [design rules](../design-rules.md).
The [virtual lamp helper](../../tools/program-pages/alone.sh) runs selected programs in isolation.

## Watch a running lamp

From your computer run `pai monitor lamp-XXXX` with the lamp’s name.
[Robot Monitor](../../../monitor/README.md) shows the past ten minutes and lets you inspect a single moment.
It displays camera images and spoken words, so use it only on a lamp you have permission to observe.

## Update these pages

From `os/` run `python3 tools/program-pages/pages.py` to regenerate the index, the facts blocks and [the bus's list](../topics.md).
Append `--check` to compare without writing. The tool uses Cargo metadata, the Rust scan and the contract.
Review indirect calls in `product_scan` when changing a wrapper. Edit the job in each page’s title.
"""


def sentence(comment):
    """The first sentence of a type's own words, without the links that only rustdoc follows."""
    text = re.sub(r"\[(`[^`\]]+`)\](?:\([^)]*\))?", r"\1", " ".join(comment.split()))
    first = re.match(r"(?:`[^`]*`|[^`])*?[.](?=\s|$)", text)
    text = re.sub(r"^`[\w/<>]+`(?: \([^)]*\))?: ", "", first[0] if first else text).rstrip(". ")
    return text[:1].upper() + text[1:]


def messages(repo):
    """{topic: (type, kind, how often, how long a value is good, what it is)}, each as its own type in pai-msgs says it."""
    found = {}
    files = {path: path.read_text().split("#[cfg(test)]\nmod ")[0] for path in sorted((repo / "os/crates/msgs/src").glob("*.rs"))}
    words = {}
    for text in files.values():
        for comment, name in re.findall(r"((?:^///.*\n)+)(?:^#\[[^\n]*\n(?:^ .*\n|^\)\]\n)*)*^pub (?:struct|enum) (\w+)", text, re.M):
            words.setdefault(name, sentence(re.sub(r"^/// ?", "", comment, flags=re.M)))
    for text in files.values():
        for owner, body in re.findall(r"^impl (\w+) \{\n(.*?)^\}", text, re.M | re.S):
            topic = re.search(r'const TOPIC: &(?:\'static )?str = "([^"]+)"', body)
            if not topic:
                continue
            said = re.search(r"fn declaration\(\).*?\{(.*?)\n    \}", body, re.S)
            said = said[1] if said else ""
            kind = re.search(r"Kind::(\w+)", said)
            consts = dict(re.findall(r"const (\w+): Duration = Duration::(from_\w+\([\d_]+\))", body))

            def time(call):
                held = re.search(rf"\.{call}\((?:Duration::)?(from_\w+\([\d_]+\)|Self::\w+)\)", said)
                value = held and re.fullmatch(r"from_(millis|secs)\(([\d_]+)\)", consts.get(held[1].removeprefix("Self::"), held[1]))
                return f"{int(value[2]) / (1000 if value[1] == 'millis' else 1):g} s" if value else "–"

            found.setdefault(topic[1], (owner, kind[1].lower() if kind else "–", time("every"), time("lasting"), words.get(owner, "–")))
    return found


def bus_list(repo, links):
    """(os/docs/topics.md, what is wrong with its words): every topic and every ask between the lamp's programs, by the code."""
    said = messages(repo)
    by_hand = dict(line.split("\t", 1) for line in (repo / WORDS).read_text().splitlines() if line and not line.startswith("#"))
    unused, why = set(by_hand), []
    topics, asks = [], []
    for name in sorted({n for n in links.names if "*" not in n} | {n for n, _ in links.links}):
        ends = {kind: links.at(name, kind)[0] for kind in ("publish", "read", "serve", "call")}
        if ends["serve"] or ends["call"]:
            asks.append((f"`{name}`", programs_named(ends["serve"]) or "–", programs_named(ends["call"]) or "–"))
        # one name can be both: `tasks/status` is said, and asked
        if (ends["publish"] or ends["read"]) and (name in said or not (ends["serve"] or ends["call"])):
            _, kind, every, good, what = said.get(name, ("–",) * 5)
            if what == "–" and name in by_hand:
                what = by_hand[name]
                unused.discard(name)
            if what == "–":
                why.append(f"{name}: say what it is, above its type in os/crates/msgs or in {WORDS}")
            topics.append((f"`{name}`", what, kind, every, good, programs_named(ends["publish"]) or "–", programs_named(ends["read"]) or "–"))
    why += [f"{name}: its row in {WORDS} can go" for name in sorted(unused)]
    rows = "\n".join(table(("Topic", "What it is", "Kind", "Said every", "Good for", "Written by", "Read by"), topics))
    services = "\n".join(table(("Service", "Answered by", "Asked by"), asks))
    text = f"""# The bus's list: every topic and every ask

Made from the code by `os/tools/program-pages/pages.py`, not by hand: {len(topics)} topics, {len(asks)} asks. How the bus works is in
[bus.md](bus.md), and what one program reads and writes is on [its own page](programs/README.md).

- **What it is** is the first sentence of the type's own words in `os/crates/msgs`; the whole of them is there, and each
  type's fields are in [msgs.md](msgs.md).
- **Kind:** `latest` is kept, so a reader that comes later gets the newest value; `event` is not.
- **Said every** is the longest its writer goes without saying it. A dash: on a change alone, or its type doesn't say.
- **Good for** is how long a value holds. A dash: until the next, or its type doesn't say.
- A dash under a program means that the scan finds none in the product, not that there can be none: an end for programs of other people, for a
  mode that is off, or one that is left over ([no-orphans](../tools/no-orphans/README.md) keeps the reasons).
- A topic whose name is put together as the program runs, such as `world/part/<name>`, may be missing here, and so may one
  end of a topic that a program reaches through a name it is given.

## Topics

{rows}
## Asks

One program asks, one answers, within a time limit ([services](bus.md#services)).

{services}"""
    return text, why


def followed(repo, seen, names):
    """`names` with the readers that only inputs.py finds: a topic handed by name to a function that listens, or walked in a list."""
    spec = importlib.util.spec_from_file_location("inputs", HERE / "inputs.py")
    inputs = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(inputs)
    with tempfile.NamedTemporaryFile("w", suffix=".json") as saved:
        json.dump({"names": seen}, saved)
        saved.flush()
        read = inputs.ends(repo, pathlib.Path(saved.name))[0]
    for program, topics in read.items():
        for topic in topics:
            names.setdefault(topic, {}).setdefault("read", {}).setdefault(program, True)
    return names


def main(argv=None):
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--repo", type=pathlib.Path, default=REPO)
    ask.add_argument("--scan", type=pathlib.Path, help="no-orphans' --json output for this checkout, to save its 45 s")
    args = ask.parse_args(argv)
    repo = args.repo.resolve()
    data, homes = design(repo), crates(repo)
    programs = inventory(repo)
    seen = scan(repo, args.scan)
    names = followed(repo, seen, product_scan(seen, programs))
    links = Ends(repo, data, names, homes, programs)
    folder, why, shown = repo / PAGES, [], []
    for program, binary in sorted(programs.items()):
        page = folder / f"{program}.md"
        block = facts(repo, data, links, program, binary)
        text = page.read_text() if page.is_file() else None
        heading = (text or "").split("\n", 1)[0]
        plain = heading.removeprefix(f"# `{program}`: ").strip()
        if not plain or plain == TODO or plain == heading:
            why.append(f"{program}: give the program one job in the title")
            plain = TODO
        shown.append((f"[`{program}`]({program}.md)", plain, f"`{binary.command()}`"))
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
        why += by_hand_problems(repo, program, binary.crate, new)
    front = folder / "README.md"
    if args.check:
        if not front.is_file() or front.read_text() != index(shown):
            why.append("README.md: the index no longer fits the programs")
    else:
        front.write_text(index(shown))
    listed, (text, wrong) = repo / TOPICS, bus_list(repo, links)
    why += wrong
    if args.check:
        if not listed.is_file() or listed.read_text() != text:
            why.append("topics.md: the bus's list no longer fits the code")
    else:
        listed.write_text(text)
    print("\n".join(why) if why else f"program pages: {len(shown)} fit the code")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
