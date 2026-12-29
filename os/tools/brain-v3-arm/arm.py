#!/usr/bin/env python3
"""Make the B arm's switch script for a test lamp from one ARM64 artifact.

    python3 -I os/tools/brain-v3-arm/arm.py ARTIFACT_DIR [--take pai-body] [--leave UNIT=REASON] [--out FILE]

ARTIFACT_DIR is a downloaded `lampos-arm64-<sha>` artifact (its binaries, `SHA256SUMS` and `TREE`). The script
switches a lamp to that build and back (barm-steps.sh.in, README.md).

What the switch takes is read from the build itself, never from a list kept here: its product units, whole; the
programs they start and what lies beside those (`install.rs`); its models by their sums (`models.json`); its skills
and SDK; and the units it no longer has (`RETIRED`). A unit stays the lamp's only by its place (the updater's own)
or by name and reason (`ASKED`, `--leave`). It refuses rather than guess.
"""

import argparse
import hashlib
import io
import json
import os
import re
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
TEMPLATE = os.path.join(HERE, "barm-steps.sh.in")
SHOWN = "/opt/pai-brain-trial/shown"
LAMPS_SKILLS = "/var/lib/pai/skills"
LAMPS_SDK = "/usr/local/lib/pai/sdk-python"
# Part of the build, but on the lamp only when it is asked for with --take. Each with its reason.
ASKED = {"pai-body": "it moves the arm: only when asked for, and on a head that is found safe for it"}
# Not the build's, but it runs the build's tools and reads its skills: the agent's gateway.
GATEWAYS = ["pai-hermes-gateway"]
# Carried for the bench, which records with it; no unit starts it.
TOOLS = ["pai-bus"]
# The units whose program reads the skills or the SDK, or makes the agent's view of them, without a word of it in the
# unit. One whose unit names a folder of theirs is shown them by that (`reads_skills`).
READERS = ["pai-skills", "pai-tasks", "pai-control", "pai-expression", "pai-skills-manage@", "pai-apps-manage@"] + GATEWAYS
SKILLS = re.compile(r"^[A-Z]\w+=.*(/var/lib/pai/skills|/usr/local/lib/pai/sdk-python)(?![\w-])", re.M)
CARRIED = "carried.tar"
PRODUCT = os.path.join("os", "deploy", "product")
INSTALL = os.path.join("os", "crates", "update", "src", "install.rs")
SDK_LIST = os.path.join("os", "crates", "update", "src", "sdk_tree_files.rs")
BRIEFS = os.path.join("os", "crates", "skills", "src", "core_agent", "briefs")
SKILL_FILE = re.compile(r'^\s*skill_file!\(\s*"([a-z0-9-]+)"\s*,\s*"([A-Za-z0-9_./-]+)"\s*\)', re.M)
CORE_BRIEF = re.compile(r'^\s*core_brief!\(\s*"([a-z0-9-]+)"\s*\)', re.M)
SDK_FILE = re.compile(r'\(\s*"([A-Za-z0-9_./-]+)"\s*,\s*include_bytes!\(\s*"([^"]+)"\s*\)\s*\)')
RUST_LIST = r"^pub const %s:[^=]*=\s*&\[(.*?)\];"
BESIDE = re.compile(r'\(\s*"([a-z0-9-]+)"\s*,\s*&\[([^\]]*)\]')
# A program of the build's as a unit's line names it, and one of the updater's at its fixed place.
PROGRAM = re.compile(r"^Exec\w+=[-@:+!|]*/opt/pai/([a-z0-9-]+)/current/([a-z0-9-]+)(?= |$)", re.M)
FIXED = re.compile(r"^Exec\w+=[-@:+!|]*(/opt/lampOS/|/usr/local/)", re.M)
UNIT = re.compile(r"[a-z0-9-]+@?\.(service|socket|timer|path|target|slice)")


class Refused(Exception):
    pass


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def sums(artifact, names):
    """The artifact's own `SHA256SUMS` lines for names, each checked against its file."""
    listed = {}
    with open(os.path.join(artifact, "SHA256SUMS")) as f:
        for line in f:
            parts = line.split()
            if len(parts) == 2 and re.fullmatch(r"[0-9a-f]{64}", parts[0]):
                listed[parts[1].lstrip("*")] = parts[0]
    lines = []
    for name in names:
        if name not in listed:
            raise Refused("%s is not in the artifact's SHA256SUMS" % name)
        path = os.path.join(artifact, name)
        if not os.path.isfile(path):
            raise Refused("%s is not in the artifact" % name)
        if sha256(path) != listed[name]:
            raise Refused("%s does not match its line in SHA256SUMS" % name)
        lines.append("%s  %s" % (listed[name], name))
    return lines


def read(root, *path):
    with open(os.path.join(root, *path), "rb") as f:
        return f.read()


def rust_list(text, name):
    """The entries of one of the updater's lists, without its comments."""
    found = re.search(RUST_LIST % name, text, re.M | re.S)
    if not found:
        raise Refused("the updater has no list %s" % name)
    return re.sub(r"//[^\n]*", "", found.group(1))


def beside(install):
    """What the updater puts beside a program, by the program."""
    found = {}
    for name in ("BESIDE", "BESIDE_IF_CARRIED"):
        for program, others in BESIDE.findall(rust_list(install, name)):
            found.setdefault(program, []).extend(re.findall(r'"([a-z0-9-]+)"', others))
    return found


def retired(install):
    """The programs the build no longer has, by the updater's own list."""
    gone = re.findall(r'\(\s*"(pai-[a-z0-9-]+)\.service"', rust_list(install, "RETIRED"))
    if not gone:
        raise Refused("the updater's RETIRED names no unit")
    return gone


def stem(unit):
    return unit.rsplit(".", 1)[0].rstrip("@")


def starts(text):
    """The part and the program a service starts; none if it isn't one of the build's."""
    hit = PROGRAM.search("".join(re.findall(r"^ExecStart=.*$", text, re.M)[:1]))
    return hit.groups() if hit else None


def units(root, take, leave):
    """The build's units that go on the lamp, by file name, and those that stay the lamp's, by reason."""
    folder = os.path.join(root, PRODUCT)
    texts = {n: read(folder, n).decode() for n in sorted(os.listdir(folder)) if UNIT.fullmatch(n)}
    stems = {stem(n) for n in texts}
    for name in list(take) + list(leave):
        if name not in stems:
            raise Refused("the build has no unit %s" % name)
    for name in take:
        if name not in ASKED or name in leave:
            raise Refused("%s is not one to ask for: %s" % (name, ", ".join(ASKED)))
    kept = {n: r for n, r in ASKED.items() if n in stems and n not in take}
    kept.update(leave)
    # Two builds of one program never run side by side: what starts a program that stays the lamp's stays with it.
    own = {stem(n): starts(t) for n, t in texts.items() if n.endswith(".service")}
    for name, why in list(kept.items()):
        kept.update({n: why for n, p in own.items() if p and p == own.get(name)})
    kept.update({stem(n): "it runs the lamp's own updater" for n, t in texts.items() if FIXED.search(t)})
    return {n: t for n, t in texts.items() if stem(n) not in kept}, kept


def programs(texts):
    """The build's programs as its units start them: each unit's, and each part's folder."""
    of, parts = {}, {}
    for name, text in texts.items():
        for part, program in PROGRAM.findall(text):
            parts.setdefault(part, set()).add(program)
        if name.endswith(".service"):
            if re.search(r"^Exec\w+=.*\\$", text, re.M):
                raise Refused("%s's start line goes on over more than one line" % name)
            of[name] = starts(text)
            if not of[name]:
                raise Refused("%s doesn't start a program of the build from /opt/pai/<part>/current/" % name)
    return of, parts


def as_shown(text):
    """The unit, with each condition on a file of the build's asked of that file. systemd looks itself, on the lamp's own
    disk, before the program has its own view: a new part was skipped there without a word (26 Dec 2026)."""
    return re.sub(r"^(?:Condition|Assert)\w+=.*$",
                  lambda line: re.sub(r"/opt/pai/(?!apps(?:/|$))", SHOWN + "/opt/", line.group()), text, flags=re.M)


def reads_skills(name, text):
    return name in READERS or bool(text and SKILLS.search(text))


def drop_in(name, text):
    """What a program of B has beside its unit: its own start line, so that a line in one of the lamp's own drop-ins
    can't win over it, and the build's parts, skills and SDK in the place where every program looks for them. One mount
    for all parts: with one for each, 45 programs starting at once waited for each other for a minute (26 Dec 2026).
    The Store apps in there are the lamp's own, and change while B is on."""
    lines = ["[Service]"]
    if text is not None:
        lines += ["ExecStart="] + re.findall(r"^ExecStart=.+$", text, re.M)
    lines += ["BindReadOnlyPaths=%s/opt:/opt/pai" % SHOWN, "BindPaths=-/opt/pai/apps:/opt/pai/apps"]
    if reads_skills(name, text):
        lines += ["BindPaths=%s/skills:%s" % (SHOWN, LAMPS_SKILLS), "BindReadOnlyPaths=%s/sdk-python:%s" % (SHOWN, LAMPS_SDK)]
    return "\n".join(lines) + "\n"


def carried_files(root, texts, of, parts):
    """Every file a build brings beside its programs, by its path in the archive."""
    install = read(root, INSTALL).decode()
    files = {}
    for skill, name in SKILL_FILE.findall(install):
        files["skills/%s/%s" % (skill, name)] = read(root, "skills", skill, name)
    for skill in CORE_BRIEF.findall(install):
        files["skills/%s/scripts/agent.py" % skill] = read(root, BRIEFS, skill + ".py")
    sdk = SDK_FILE.findall(read(root, SDK_LIST).decode())
    for name, source in sdk:
        files["sdk-python/" + name] = read(root, os.path.dirname(SDK_LIST), source)
    if not sdk or not any(name.startswith("skills/") for name in files):
        raise Refused("the updater's lists of skills and of the SDK name no file")
    for name, text in texts.items():
        files["units/" + name] = as_shown(text).encode()
    for name in of:
        files["units/%s.d/zz-b-arm.conf" % name] = drop_in(name[:-len(".service")], texts[name]).encode()
    for name in GATEWAYS:
        files["gateways/%s.service.d/zz-b-arm.conf" % name] = drop_in(name, None).encode()
    files["programs"] = "".join("%s %s %s\n" % (n, *of[n]) for n in sorted(of)).encode()
    models = []
    for entry in json.loads(read(root, PRODUCT, "models.json"))["models"]:
        part, _, rest = entry["path"].removeprefix("/opt/pai/").partition("/")
        if not entry["path"].startswith("/opt/pai/") or not rest or re.search(r"\s|(^|/)\.\.(/|$)", entry["path"]):
            raise Refused("models.json names a file outside /opt/pai/<part>/: %r" % entry["path"])
        if part in parts:
            models.append("%s %s/%s\n" % (entry["sha256"], part, rest))
    files["models"] = "".join(models).encode()
    files["pai.conf"] = read(root, PRODUCT, "pai.conf")
    if any(".." in name.split("/") for name in files):
        raise Refused("a carried file's path leaves its folder")
    return files


def write_carried(files, path):
    """The archive itself, the same bytes from the same commit: root's, readable by all."""
    folders = sorted({"/".join(name.split("/")[:n]) for name in files for n in range(1, name.count("/") + 1)})
    with tarfile.open(path, "w", format=tarfile.USTAR_FORMAT) as tar:
        for name in folders:
            entry = tarfile.TarInfo(name)
            entry.type, entry.mode = tarfile.DIRTYPE, 0o755
            tar.addfile(entry)
        for name in sorted(files):
            entry = tarfile.TarInfo(name)
            entry.size, entry.mode = len(files[name]), 0o644
            tar.addfile(entry, io.BytesIO(files[name]))


def make(artifact, root, take=(), leave=None, *, arm_off=False):
    return plan(artifact, root, take, leave, arm_off=arm_off)[0]


def plan(artifact, root, take=(), leave=None, *, home=False, arm_off=False):
    """The switch script, its input files and the models the lamp must have."""
    if arm_off and (home or "pai-body" in take):
        raise Refused("--arm-off keeps the arm off: it cannot go with a build that takes pai-body")
    texts, kept = units(root, list(take), dict(leave or {}))
    of, parts = programs(texts)
    install = read(root, INSTALL).decode()
    for program, others in beside(install).items():
        for names in parts.values():
            if program in names:
                names.update(others)
    stop = retired(install)
    both = [n for n in stop if n + ".service" in texts]
    if both:
        raise Refused("the build has %s and says it is retired" % ", ".join(both))
    names = sorted({p for part in parts.values() for p in part} | set(TOOLS))
    listed = sums(artifact, names)
    carried = os.path.join(artifact, CARRIED)
    files = carried_files(root, texts, of, parts)
    write_carried(files, carried)
    tree = "unknown"
    if os.path.isfile(os.path.join(artifact, "TREE")):
        tree = read(artifact, "TREE").decode().strip()
    text = read(HERE, "barm-steps.sh.in").decode()
    fill = {
        "@SOURCE@": "the artifact of tree %s" % tree,
        "@COUNT@": str(len(names)),
        "@KEPT@": "\n".join("#   %s: %s" % pair for pair in sorted(kept.items())) or "#   none",
        "@STOP@": " ".join(stop),
        "@READERS@": " ".join([n[:-len(".service")] for n in of if reads_skills(n[:-len(".service")], texts[n])] + GATEWAYS),
        "@GATEWAYS@": " ".join(GATEWAYS),
        "@HOME@": "1" if home else "0",
        "@ARMOFF@": "1" if arm_off else "0",
        "@ASKED@": " ".join(ASKED),
        "@PARTS@": " ".join("%s:%s" % (p, ",".join(sorted(parts[p]))) for p in sorted(parts)),
        "@SUMS@": "\n".join(listed + ["%s  %s" % (sha256(carried), CARRIED)]),
    }
    for key, value in fill.items():
        if text.count(key) != 1:
            raise Refused("the template's %s is not there exactly once" % key)
        text = text.replace(key, value)
    return text, names + [CARRIED], files["models"].decode().splitlines()


def reasoned(text):
    name, _, why = text.partition("=")
    if not name or not why.strip():
        raise argparse.ArgumentTypeError("UNIT=REASON, as the exception is written down with its reason")
    return name, " ".join(why.split())


def main(argv):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("artifact", help="a downloaded lampos-arm64-<sha> artifact's folder")
    p.add_argument("--take", nargs="*", default=[], metavar="UNIT", help="what goes on only when asked for: %s" % ", ".join(ASKED))
    p.add_argument("--leave", action="append", type=reasoned, default=[], metavar="UNIT=REASON", help="a unit that stays the lamp's own")
    p.add_argument("--root", default=ROOT, help="the repo at the artifact's commit (default: this one)")
    p.add_argument("--arm-off", action="store_true", help="for a lamp whose arm stays off: `on` changes nothing unless it is off and held off")
    p.add_argument("--out", help="write here (default: standard output)")
    args = p.parse_args(argv)
    try:
        text = make(args.artifact, args.root, args.take, dict(args.leave), arm_off=args.arm_off)
    except (Refused, OSError) as error:
        print("arm.py: %s" % error, file=sys.stderr)
        return 1
    if args.out:
        with open(args.out, "w") as f:
            f.write(text)
        os.chmod(args.out, 0o755)
        print("%s  %s" % (hashlib.sha256(text.encode()).hexdigest(), args.out), file=sys.stderr)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
