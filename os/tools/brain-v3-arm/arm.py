#!/usr/bin/env python3
"""Make the B arm's switch script for a test lamp from one ARM64 artifact.

    python3 -I os/tools/brain-v3-arm/arm.py ARTIFACT_DIR [--swap ...] [--new ...] [--stop ...] [--tools ...] [--out FILE]

ARTIFACT_DIR is a downloaded `lampos-arm64-<sha>` artifact (its binaries,
`SHA256SUMS` and `TREE`). The script switches the named programs to that
build on a lamp and back (barm-steps.sh.in, README.md). Each binary's hash
is taken from the artifact's own `SHA256SUMS` after the file is checked
against it, and each added unit is the repo's own, with its start line
pointed at the trial folder. So the script is never copied out of a
comment by hand. Beside the binaries it writes `carried.tar`: the build's
skill folders and Python SDK, by the updater's own lists. It refuses rather than guess: a binary absent or not
matching its sum, an added part with no unit, a unit that doesn't start
its program from `/opt/pai/<part>/current/`.
"""

import argparse
import hashlib
import io
import os
import re
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
TEMPLATE = os.path.join(HERE, "barm-steps.sh.in")
BIN = "/opt/pai-brain-trial/bin"

# The set the main test lamp runs (#11876): today's programs on B's
# binaries, Brain v3's own parts added, and the recorder carried.
# Every program that takes pai-mind.service as a caller is swapped or added:
# today's build refuses the mind's asks (arm-test.py, TheRepo). pai-eyes is swapped
# so the build's own look pace reaches the lamp (#12388; #11876, the PM's 04:16).
# pai-control is swapped so B's gate for a computer's camera, microphone and speaker (the privacy slide
# open and the lamp not muted, in place of the ring's red dot: the product owner's yes, #12464 c7973356651)
# reaches the lamp; A's pai-control still asks for the dot.
# pai-bridge and pai-seen are swapped for the switch after 10:00 on 23 Dec, so the red dot's drawing
# goes with its last askers: the new bridge and the camera snapshot (the PM's 08:50, #12464 c7975499673).
# pai-name is swapped so a build's own ears are tested: on 23 Dec a build with #12674 ran beside the
# lamp's pai-name of 20 Dec, and its loudness test measured the old one (#12464).
SWAP = ["pai-world", "pai-expression", "pai-skills", "pai-tasks",
        "pai-voice", "pai-actions", "pai-body", "pai-memory", "pai-eyes", "pai-control", "pai-bridge", "pai-seen",
        "pai-name", "pai-schedule"]
# pai-thought is the Dec 22 design's stream (#11876 c7959402467): it hears by the swapped voice's
# hearing/line, and asks its model through the relay credential pai-mind uses.
# pai-mind judges whether a line was for the lamp too, on call/verdict: without that every talk the stream
# asks that answers a line is held as not for the lamp (the PM's 05:05, item 2).
# pai-act is the shared action layer (the Curious Lamp, 23 Dec 2026): the one writer of what the
# lamp's minds ask the parts, in pai-choice's place, so the step's acts are carried out once.
# pai-stop says stop/heard to pai-mind (contract 0.50): the stop model is in the program, and its two
# front-end files are the ones the lamp has for pai-name.
NEW = ["pai-posture", "pai-gate", "pai-attention", "pai-mind", "pai-learn", "pai-light",
       "pai-thought", "pai-act", "pai-stop", "pai-search"]
# Today's programs kept down while B is on: pai-policy, which Brain v3 removed (#11999), and
# pai-mood, whose feeling is pai-expression's (contract 0.175), and
# pai-call, the judge as a program of its own, which runs inside pai-mind (24 Dec 2026). The
# choice, pai-choice, is gone too: pai-act carries the stream's acts out, so no B carries a decider.
STOP = ["pai-policy", "pai-mood", "pai-call"]
# What does the old voice's job without it (docs/hear-and-speak.md): its microphone and speaker, its hearing, its
# speech, and whose voice said a line, which pai-hear asks (contract 0.332); that one reads the model of the lamp's own
# pai-voice folder. With --new-voice they are added and it is stopped, as both want the same devices and topics.
NEW_VOICE = ["pai-sound", "pai-hear", "pai-speak", "pai-same-voice"]
# What another program takes over from the old voice, as lines added to its unit where that is gone: pai-light draws
# the ring then, or it stays dark.
TAKES_OVER = {"pai-light": os.path.join("os", "crates", "light", "pai-light-draws.conf")}
# And whose program they need beside them: pai-hear reads a line from the plain microphone, which pai-ears gives.
VOICE_SWAP = ["pai-ears"]
# And what else the old voice did: the lamp's yeses on consent/state and the settings asked for on voice/set are
# setup's settings program's (docs/setup.md, "The settings program"). Without it nobody says them once the voice is stopped.
VOICE_NEW = ["pai-setup-settings"]
# A part whose unit has another name than the program it starts.
PROGRAMS = {"pai-setup-settings": "pai-setup"}
TOOLS = ["pai-bus"]
# What a swapped program starts beside its own binary (the PM's 04:35 on #11876): carried with it,
# as a tool is, whenever that program is swapped, on top of what `on` copies from its A folder (the
# models, libraries and helpers there; the PM's 05:05), so B's own build of each is the one run. pai-voice starts the same-voice check
# (voice/src/same_voice.rs, `beside_voice`) and the turn-end worker (coordinator/endpoint.rs, for
# the product's `--endpoint smart-turn-fast`) from its own folder.
# pai-body has pai-body-measure and pai-body-mood beside it (Bench M2 (b) on #12446).
HELPERS = {"pai-voice": ["pai-same-voice", "pai-turn-end"], "pai-body": ["pai-body-measure", "pai-body-mood"]}
# What systemd starts for an added part, each by a socket: the unit of one act of the library
# (contract 0.197), which runs the part's own program.
SOCKETS = {"pai-act": ["pai-act-run"]}
# Settings a swapped program takes from the build's own unit, where that says something else than
# the lamp's: a part that moved to another program needs them there. Once the volume
# is the voice's, it needs its mixer and its folder, and pai-actions no longer has that folder. Both units
# with it, as root and as pai, would leave it to whichever starts last. `back` starts the lamp's own
# pai-actions, whose unit takes the folder and all in it again.
OWN_SETTINGS = {"pai-voice": ["StateDirectory", "StateDirectoryMode", "PAI_OUTPUT_CAPS_DIR", "PAI_MIXER_CARD", "PAI_MIXER_CONTROL"],
                "pai-actions": ["StateDirectory"],
                "pai-ears": ["PAI_BUS_AUDIO"],
                # Who may ask it for a linked account: it has read this itself since it answers the talk.
                "pai-services": ["PAI_PRIVATE_ROOM"]}
# How the voice has the mind's answers (its PAI_SECOND_AGENT_URL): as talks on
# voice/say, the only way.
HEAR = "bus:voice/say"
# What a build brings beside its programs, in one file: the product's skill folders as the updater
# places them, and the Python SDK a skill's script and the agent's tools are written with. Each list
# is the updater's own, read from the build's source.
CARRIED = "carried.tar"
INSTALL = os.path.join("os", "crates", "update", "src", "install.rs")
SDK_LIST = os.path.join("os", "crates", "update", "src", "sdk_tree_files.rs")
BRIEFS = os.path.join("os", "crates", "skills", "src", "core_agent", "briefs")
SKILL_FILE = re.compile(r'^\s*skill_file!\(\s*"([a-z0-9-]+)"\s*,\s*"([A-Za-z0-9_./-]+)"\s*\)', re.M)
CORE_BRIEF = re.compile(r'^\s*core_brief!\(\s*"([a-z0-9-]+)"\s*\)', re.M)
SDK_FILE = re.compile(r'\(\s*"([A-Za-z0-9_./-]+)"\s*,\s*include_bytes!\(\s*"([^"]+)"\s*\)\s*\)')
# The units that read those two folders, or make the agent's view of them: each is shown the build's
# while B is on. A name ending in @ is started by its socket, when it is asked something.
FOLDERS = ["pai-skills", "pai-tasks", "pai-control", "pai-voice", "pai-expression", "pai-hermes-gateway", "pai-skills-manage@", "pai-apps-manage@"]
NAME = re.compile(r"pai-[a-z0-9-]+")
WORDS = {n: w for n, w in enumerate(
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen "
    "fifteen sixteen seventeen eighteen nineteen twenty".split())}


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


def carried_files(root):
    """Every file a build brings beside its programs, by its path in the archive."""
    def read(*path):
        with open(os.path.join(root, *path), "rb") as f:
            return f.read()
    install = read(INSTALL).decode()
    files = {}
    for skill, name in SKILL_FILE.findall(install):
        files["skills/%s/%s" % (skill, name)] = read("skills", skill, name)
    for skill in CORE_BRIEF.findall(install):
        files["skills/%s/scripts/agent.py" % skill] = read(BRIEFS, skill + ".py")
    sdk = SDK_FILE.findall(read(SDK_LIST).decode())
    for name, source in sdk:
        files["sdk-python/" + name] = read(os.path.dirname(SDK_LIST), source)
    if not sdk or not any(name.startswith("skills/") for name in files):
        raise Refused("the updater's lists of skills and of the SDK name no file")
    if any(".." in name.split("/") for name in files):
        raise Refused("a carried file's path leaves its folder")
    return files


def write_carried(root, path):
    """The archive itself, the same bytes from the same commit: root's, readable by all."""
    files = carried_files(root)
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
    return files


def unit_file(root, name):
    """An added part's unit as the repo has it: the product folder, else its crate's own."""
    product = os.path.join(root, "os", "deploy", "product", name + ".service")
    if os.path.isfile(product):
        return product
    crate = os.path.join(root, "os", "crates", name[len("pai-"):], name + ".service")
    if os.path.isfile(crate):
        return crate
    raise Refused("%s has no unit in os/deploy/product or its crate" % name)


def socket_texts(root, name, part):
    """A socket's own unit, and the one started for each connection, run from the trial folder."""
    with open(os.path.join(root, "os", "deploy", "product", name + ".socket")) as f:
        socket = "".join(line for line in f if not line.startswith("#")).strip("\n")
    return [(name + ".socket", socket), (name + "@.service", unit_text(root, name + "@", part))]


def unit_text(root, name, program=None):
    """The unit with its comments dropped and its start line pointed at the trial folder."""
    program = program or PROGRAMS.get(name, name)
    with open(unit_file(root, name)) as f:
        lines = [line.rstrip("\n") for line in f if not line.startswith("#")]
    start = re.compile(r"^ExecStart=/opt/pai/[a-z0-9-]+/current/%s( |$)" % re.escape(program))
    hits = [i for i, line in enumerate(lines) if start.match(line)]
    if len(hits) != 1:
        raise Refused("%s's unit does not start it from /opt/pai/<part>/current/ exactly once" % name)
    i = hits[0]
    lines[i] = re.sub(r"^ExecStart=/opt/pai/[a-z0-9-]+/current/", "ExecStart=%s/" % BIN, lines[i])
    if any(line == "UNIT" for line in lines):
        raise Refused("%s's unit has a line the script's here-document would end on" % name)
    return "\n".join(lines).strip("\n")


def with_lines(unit, added):
    """A unit's text with a drop-in's lines at the end of their sections, as systemd reads the two together."""
    sections, section = {}, None
    for line in added.split("\n"):
        if line.startswith("["):
            section = sections.setdefault(line, [])
        elif line and not line.startswith("#"):
            section.append(line)
    out, inside = [], None
    for line in unit.split("\n") + ["["]:
        if line.startswith("["):
            out += sections.pop(inside, [])
            inside = line
        out.append(line)
    if sections:
        raise Refused("the added lines are for a section the unit does not have: %s" % ", ".join(sections))
    return "\n".join(out[:-1])


def taking_over(root, name):
    """An added part's unit where the old voice is gone, its start line in the trial folder too."""
    unit = unit_text(root, name)
    if name not in TAKES_OVER:
        return unit
    with open(os.path.join(root, TAKES_OVER[name])) as f:
        added = re.sub(r"^ExecStart=/opt/pai/[a-z0-9-]+/current/", "ExecStart=%s/" % BIN, f.read(), flags=re.M)
    return with_lines(unit, added)


def own_line(root, name):
    """A swapped program's start line as the build's own unit has it, as a case of the script's own_line."""
    line = [l for l in unit_text(root, name).split("\n") if l.startswith("ExecStart=%s/" % BIN)][0]
    if line.endswith("\\"):
        raise Refused("%s's start line goes on over more than one line" % name)
    return "  %s) cat <<'UNIT'\n%s\nUNIT\n  ;;" % (name, line)


def own_settings(root, name):
    """The lines of OWN_SETTINGS in a swapped program's own unit, as a case of the script's own_settings.
    A folder the unit doesn't have is taken from the lamp's by the empty line systemd resets it with."""
    keys = OWN_SETTINGS.get(name, [])
    with open(unit_file(root, name)) as f:
        lines = [l.rstrip("\n") for l in f]
    said = [l for l in lines for k in keys if l.startswith((k + "=", "Environment=" + k + "="))]
    if "StateDirectory" in keys and not any(l.startswith("StateDirectory=") for l in said):
        said.insert(0, "StateDirectory=")
    return "  %s) cat <<'UNIT'\n%s\nUNIT\n  ;;" % (name, "\n".join(said)) if said else ""


def make(artifact, root, swap, new, tools, stop=(), own=()):
    stop = list(stop)
    for name in own:
        if name not in swap:
            raise Refused("%s is not swapped, so it has no start line to choose" % name)
    for part, why in (("pai-mind", "the voice on the lamp may not know the bus way"),
                      ("pai-thought", "the voice on the lamp may not say hearing/line")):
        if part in new and "pai-voice" not in swap + stop:
            raise Refused("%s needs pai-voice swapped: %s" % (part, why))
    # All of them or none: one alone leaves the lamp deaf or dumb, and with the old voice each fights it for its place.
    there = [b for b in NEW_VOICE if b in new]
    if there != (NEW_VOICE if "pai-voice" in stop else []):
        raise Refused("pai-voice is stopped for %s together, and for nothing less" % ", ".join(NEW_VOICE))
    # A swapped program's helpers go with it, as tools do.
    tools = tools + [h for b in swap for h in HELPERS.get(b, []) if h not in swap + new + tools]
    for name in swap + new + tools + stop:
        if not NAME.fullmatch(name):
            raise Refused("not a program's name: %r" % name)
    write_carried(root, os.path.join(artifact, CARRIED))
    names = [PROGRAMS.get(name, name) for name in swap + new + tools]
    if len(set(names + stop)) != len(names + stop) or any(part in names for part in PROGRAMS):
        raise Refused("a program is named twice")
    for name in swap:
        unit_file(root, name)  # a swap reads the lamp's own unit, which the product must have
    with open(TEMPLATE) as f:
        text = f.read()
    tree = ""
    if os.path.isfile(os.path.join(artifact, "TREE")):
        with open(os.path.join(artifact, "TREE")) as f:
            tree = f.read().strip()
    text_of = taking_over if "pai-voice" in stop else unit_text
    texts = [(n + ".service", text_of(root, n)) for n in new]
    sockets = [s for b in new for s in SOCKETS.get(b, [])]
    texts += [t for b in new for s in SOCKETS.get(b, []) for t in socket_texts(root, s, b)]
    units = ["  cat > $U/%s <<'UNIT'\n%s\nUNIT" % text for text in texts]
    count = len(names)
    fill = {
        "@SOURCE@": "the artifact of tree %s" % (tree or "unknown"),
        "@COUNT@": WORDS.get(count, str(count)),
        "@SWAP@": " ".join(swap),
        "@NEW@": " ".join(new),
        "@STOP@": " ".join(stop),
        "@TOOLS@": " ".join(tools),
        "@SOCKETS@": " ".join(sockets),
        "@HEAR@": HEAR,
        "@RUNS@": "\n".join("  %s) echo %s;;" % pair for pair in PROGRAMS.items()),
        "@OWN@": "\n".join(own_line(root, name) for name in own),
        "@SETTINGS@": "\n".join(filter(None, (own_settings(root, name) for name in swap))),
        "@FOLDERS@": " ".join(FOLDERS),
        "@SUMS@": "\n".join(sums(artifact, names) + ["%s  %s" % (sha256(os.path.join(artifact, CARRIED)), CARRIED)]),
        "@UNITS@": "\n".join(units),
    }
    for key, value in fill.items():
        if text.count(key) != 1:
            raise Refused("the template's %s is not there exactly once" % key)
        text = text.replace(key, value)
    return text


def main(argv):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("artifact", help="a downloaded lampos-arm64-<sha> artifact's folder")
    p.add_argument("--swap", nargs="*", default=SWAP, help="today's programs run from B's binaries")
    p.add_argument("--new", nargs="*", default=NEW, help="Brain v3's own parts, added with their units")
    p.add_argument("--stop", nargs="*", default=STOP, help="today's programs kept down while B is on")
    p.add_argument("--new-voice", action="store_true",
                   help="%s in pai-voice's place, with the build's %s" % (", ".join(NEW_VOICE + VOICE_NEW), ", ".join(VOICE_SWAP)))
    p.add_argument("--own-line", nargs="*", default=[], metavar="PROGRAM",
                   help="swapped programs that start with the build's own arguments, not the lamp's")
    p.add_argument("--tools", nargs="*", default=TOOLS, help="carried with no unit")
    p.add_argument("--root", default=ROOT, help="the repo at the artifact's commit (default: this one)")
    p.add_argument("--out", help="write here (default: standard output)")
    args = p.parse_args(argv)
    if args.new_voice:
        args.swap = [b for b in args.swap if b != "pai-voice"]
        args.swap += [b for b in VOICE_SWAP if b not in args.swap]
        args.new, args.stop = NEW_VOICE + VOICE_NEW + args.new, args.stop + ["pai-voice"]
    try:
        text = make(args.artifact, args.root, args.swap, args.new, args.tools, args.stop, args.own_line)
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
