#!/usr/bin/env python3
"""Each field of `world/state` on one page (os/docs/world-fields.md), for our programs and for developers'.

    world_fields.py            writes the page
    world_fields.py --check    writes nothing; exits 1 and says why when the types have a field world-fields.tsv doesn't
                               name, or the other way round, when a source named there isn't read by `pai-world`, or when the
                               page is an old one

Which fields there are, and which stay on the lamp, comes from the types (crates/msgs). What a field is, who says it, which
part it belongs to and how often it changed in a counted hour stand in world-fields.tsv. Python only: nothing is built.
"""
import argparse
import importlib.util
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
MSGS = "os/crates/msgs/src"
BRIDGE = "sdk/bridge/src/talk_lines.rs"
PAGE, LIST = "os/docs/world-fields.md", "os/tools/program-pages/world-fields.tsv"
# From what hardly ever changes to what changes all the time.
PARTS = {"me": "who the lamp is", "can": "what it is able to do", "known": "whom it knows", "today": "the day, its timers and its work",
         "room": "what it knows of its place", "happened": "what came to pass, each thing once and with its number",
         "apps": "what developers' programs tell", "now": "what is so at this moment"}
# Those that are said as a message of their own already, `world/part/<name>`, and not in `world/state` itself.
APART = {"me": "WorldMe", "room": "RoomKnown", "known": "WorldKnown", "today": "WorldToday", "can": "WorldCan"}


def module(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    found = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(found)
    return found


def members(source, name):
    """[(the name on the wire, its type, whether it is laid flat)] of a struct, or None."""
    body = re.search(rf"^pub struct {name} \{{\n(.*?)^\}}", source, re.S | re.M)
    if not body:
        return None
    out, marks = [], ""
    for line in map(str.strip, body[1].splitlines()):
        field = re.match(r"pub (?:r#)?(\w+): (.*?),?$", line)
        if field:
            renamed = re.search(r'rename = "([^"]+)"', marks)
            out.append((renamed[1] if renamed else field[1], field[2], "flatten" in marks))
            marks = ""
        elif not line.startswith("//"):
            marks += line
    return out


def fields(source):
    """Every field of `WorldView`, those of a group by `group.field`."""
    out = []
    for name, kind, flat in members(source, "WorldView") or []:
        inner = members(source, re.sub(r"^Option<(.*)>$", r"\1", kind).split("::")[-1])
        if flat:
            out += [field for field, _, _ in inner or []]
        elif inner and name != "focus":
            for field, within, _ in inner:
                deeper = members(source, "WorldNow") if within.endswith("WorldNow") else None
                out += [f"{name}.{field}.{one}" for one, _, _ in deeper] if deeper else [f"{name}.{field}"]
        else:
            out.append(name)
    for part, kind in APART.items():
        out += [f"{part}/{field}" for field, _, _ in members(source, kind) or []]
    return out


def of_view(source):
    """What `WorldView` itself says. Other types have constants and lists of the same names."""
    return "\n".join(re.findall(r"^impl WorldView \{\n(.*?)^\}", source, re.S | re.M))


def named(source, constants):
    return [re.search(rf'const {name}: &str = "([^"]+)"', of_view(source))[1] for name in constants]


def kept_from_skills(source):
    """The fields no skill gets, by `WorldView::for_skills`."""
    body = re.search(r"let private = \[(.*?)\];", of_view(source), re.S)
    return named(source, re.findall(r"Self::(\w+)", body[1])) if body else []


def kept_on_the_lamp(source):
    """The fields no program over the bridge gets, by `FIELDS_STAY_ON_THE_LAMP`."""
    body = re.search(r"FIELDS_STAY_ON_THE_LAMP: [^=]*= &\[(.*?)^\];", source, re.S | re.M)
    return named(source, re.findall(r"\(WorldView::TOPIC, WorldView::(\w+)\)", body[1])) if body else []


def altered_by_bridge(source):
    """Those the bridge takes out or tells otherwise by itself, from its own list: ([left out], [told in part])."""
    body = re.search(r"^const NOT_TOLD: [^=]*= &\[(.*?)^\];", source, re.S | re.M)
    kind = re.search(r'^const SPOKE_KIND: &str = "(\w+)"', source, re.M)
    return re.findall(r'\(WorldState::TOPIC, "([^"]+)"\)', body[1]) if body else [], [kind[1]] if kind else []


def listed(text):
    rows, why = {}, []
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 5 or not all(part.strip() for part in parts):
            why.append(f"world-fields.tsv line {number}: field, part, who says it, changes an hour and words, with a tab between them")
        elif parts[1] not in PARTS or not re.fullmatch(r"\.|\d+", parts[3]):
            why.append(f"world-fields.tsv line {number}: the part is one of {', '.join(PARTS)}, the changes a number or a point")
        elif parts[0] in rows:
            why.append(f"world-fields.tsv line {number}: {parts[0]} stands there already")
        else:
            rows[parts[0]] = parts[1:]
    return rows, why


def problems(there, rows, read):
    why = [f"{field} is in world/state and not in world-fields.tsv: say there what it is and who says it" for field in there if field not in rows]
    why += [f"world-fields.tsv: world/state has no {field} any more, so its line can go" for field in rows if field not in there]
    for field, (_, who, _, _) in rows.items():
        if not who.startswith("-"):
            why += [f"world-fields.tsv: {field} comes from {topic}, and pai-world doesn't read that" for topic in who.split() if topic not in read]
    return why


def often(count):
    if count == ".":
        return "–"
    number = int(count)
    return "each message" if number > 24000 else f"{number:,}"


def goes_out(field, private):
    """Whether it is given out: `in part` where only something inside it is held back, by the list `private`."""
    if "/" in field or any(field == name or field.startswith(name + ".") for name in private):
        return "no"
    return "in part" if any(name.startswith(field + ".") for name in private) else "yes"


def page(there, rows, on_lamp, from_skills, table):
    out = ["# `world/state`, field by field", "",
           "<!-- made by os/tools/program-pages/world_fields.py from the types and world-fields.tsv, not by hand -->", "",
           "`world/state` is the one place that tells what is so on the lamp, for our programs and for developers' ones. "
           "`pai-world` alone writes it. It puts together what the senses and the programs say, and judges nothing. How each "
           "field is worked out stands in [world.md](world.md); who still goes round it in [inputs.md](inputs.md).", "",
           "**What is so comes from here. What somebody may, must or must stop, and the answer to one's own question, comes "
           "straight from whoever has the say.** So a stop, a touch, the slide and a mute are here to be known of, and nobody "
           "acts by them from here.", "",
           "**A field that is missing is not a no.** Its source may be silent. Today a 0 or a false can mean that as well.", "",
           "**Who gets it:** *programs* are those that listen over the bridge, by `FIELDS_STAY_ON_THE_LAMP` in `pai-msgs` and the bridge's own list (`talk_lines.rs`); *skills* "
           "are those on the lamp, by `WorldView::for_skills`. *In part* is a field of which something inside stays. In each "
           "part the fields that programs get come first.", "",
           "`me/…` and `room/…` are parts said as messages of their own, `world/part/<name>`, only when they change. "
           "`parts` in `world/state` says which of each is so now, and a reader takes them by `PartsHeld` "
           "([0.600](contract/0.600.md)).", "",
           "*Changes an hour:* counted on one lamp at a desk, on 31 December 2026 from 13:30 to 14:30, and only a first idea of "
           "how it is elsewhere. – is a field that hour didn't have.", ""]
    part_of = {part: [field for field in there if rows[field][0] == part] for part in PARTS}
    out += table(("Part", "What it holds", "Fields today"),
                 [(f"`{part}`", words, str(len(part_of[part])) if part_of[part] else "not yet") for part, words in PARTS.items()])
    for part, words in PARTS.items():
        if not part_of[part]:
            continue
        lines = []
        for field in sorted(part_of[part], key=lambda one: goes_out(one, on_lamp) == "no"):
            _, who, count, what = rows[field]
            says = who[1:] if who.startswith("-") else " ".join(f"`{topic}`" for topic in who.split())
            lines.append((f"`{field}`", what, says, often(count), goes_out(field, on_lamp), goes_out(field, from_skills)))
        out += [f"## `{part}`: {words}", ""] + table(("Field", "What it is", "Who says it", "Changes an hour", "Programs", "Skills"), lines)
    return "\n".join(out).rstrip() + "\n"


def main(argv=None):
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--repo", type=pathlib.Path, default=REPO)
    ask.add_argument("--scan", type=pathlib.Path, help="no-orphans' --json output for this checkout, to save its 45 s")
    args = ask.parse_args(argv)
    repo = args.repo.resolve()
    source = "".join(path.read_text() for path in sorted((repo / MSGS).glob("*.rs")))
    there, on_lamp, from_skills = fields(source), kept_on_the_lamp(source), kept_from_skills(source)
    left_out, otherwise = altered_by_bridge((repo / BRIDGE).read_text())
    on_lamp += left_out + [f"{field}.its kind" for field in otherwise]
    rows, why = listed((repo / LIST).read_text())
    inputs = module("inputs")
    why += problems(there, rows, inputs.ends(repo, args.scan)[0][inputs.WORLD])
    if not there or not left_out or not otherwise or not from_skills:
        why.append("the types of world/state, or the lists of what stays, aren't where they were: world_fields.py has to learn it")
    if not why:
        text = page(there, rows, on_lamp, from_skills, module("pages").table)
        if not args.check:
            (repo / PAGE).write_text(text)
        elif not (repo / PAGE).is_file() or (repo / PAGE).read_text() != text:
            why.append(f"{PAGE} is an old one: run os/tools/program-pages/world_fields.py")
    print("\n".join(why) if why else f"world/state: {len(there)} fields, each with its words and its source")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
