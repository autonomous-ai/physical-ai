#!/usr/bin/env python3
"""Make the B arm's switch script for a test lamp from one ARM64 artifact.

    python3 -I os/tools/brain-v3-arm/arm.py ARTIFACT_DIR [--swap ...] [--new ...] [--stop ...] [--tools ...] [--out FILE]

ARTIFACT_DIR is a downloaded `lampos-arm64-<sha>` artifact (its binaries,
`SHA256SUMS` and `TREE`). The script switches the named programs to that
build on a lamp and back (barm-steps.sh.in, README.md). Each binary's hash
is taken from the artifact's own `SHA256SUMS` after the file is checked
against it, and each added unit is the repo's own, with its start line
pointed at the trial folder. So the script is never copied out of a
comment by hand. It refuses rather than guess: a binary absent or not
matching its sum, an added part with no unit, a unit that doesn't start
its program from `/opt/pai/<part>/current/`.
"""

import argparse
import hashlib
import os
import re
import sys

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
# pai-bridge is swapped for the switch after 10:00 on 23 Dec, so the red dot's drawing goes with its last
# askers: the new bridge and the camera snapshot (the PM's 08:50, #12464 c7975499673).
# pai-name is swapped so a build's own ears are tested: on 23 Dec a build with #12674 ran beside the
# lamp's pai-name of 20 Dec, and its loudness test measured the old one (#12464).
SWAP = ["pai-world", "pai-expression", "pai-skills", "pai-tasks",
        "pai-voice", "pai-actions", "pai-body", "pai-memory", "pai-eyes", "pai-control", "pai-bridge",
        "pai-name"]
# pai-thought is the Dec 22 design's stream (#11876 c7959402467): it hears by the swapped voice's
# hearing/line, and asks its model through the relay credential pai-mind uses.
# pai-call is the one writer of call/verdict (contract 0.17): without it every talk the stream asks that
# answers a line is held as not for the lamp (the PM's 05:05, item 2).
# pai-act is the shared action layer (the Curious Lamp, 23 Dec 2026): the one writer of what the
# lamp's minds ask the parts, in pai-choice's place, so the step's acts are carried out once.
# pai-stop says stop/heard to pai-call (contract 0.50): the stop model is in the program, and its two
# front-end files are the ones the lamp has for pai-name.
NEW = ["pai-posture", "pai-gate", "pai-attention", "pai-mind", "pai-learn", "pai-light",
       "pai-thought", "pai-call", "pai-act", "pai-stop", "pai-search"]
# Today's programs kept down while B is on: pai-policy, which Brain v3 removed (#11999), and
# pai-mood, whose sleep rule and feeling are pai-thought's (`mood/state`, 23 Dec 2026). The
# choice, pai-choice, is gone too: pai-act carries the stream's acts out, so no B carries a decider.
# pai-seen runs inside pai-eyes (24 Dec 2026): today's own beside it would send each frame twice.
STOP = ["pai-policy", "pai-mood", "pai-seen"]
# What B's unit of a swapped program gives it that a lamp's older unit may lack: from this option of its
# start line on, and the [Service] lines that go with it, put in its drop-in when the lamp's line has not
# the option. Read from the product unit, so there is one place that says them.
GAINED = {"pai-eyes": ("--seen-state", ("SetCredential=", "LoadCredential=", "Environment=PAI_SEEN_",
                                        "StateDirectory="))}
TOOLS = ["pai-bus"]
# What a swapped program starts beside its own binary (the PM's 04:35 on #11876): carried with it,
# as a tool is, whenever that program is swapped, on top of what `on` copies from its A folder (the
# models, libraries and helpers there; the PM's 05:05), so B's own build of each is the one run. pai-voice starts the same-voice check
# (voice/src/same_voice.rs, `beside_voice`) and the turn-end worker (coordinator/endpoint.rs, for
# the product's `--endpoint smart-turn-fast`) from its own folder.
# pai-body has pai-body-measure and pai-body-mood beside it (Bench M2 (b) on #12446).
HELPERS = {"pai-voice": ["pai-same-voice", "pai-turn-end"], "pai-body": ["pai-body-measure", "pai-body-mood"]}
# How the voice hands a line to the mind (its PAI_SECOND_AGENT_URL): the bus
# ask mind/hear (#12011), the only way since the chat door went.
HEAR = "bus:mind/hear"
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


def unit_file(root, name):
    """An added part's unit as the repo has it: the product folder, else its crate's own."""
    product = os.path.join(root, "os", "deploy", "product", name + ".service")
    if os.path.isfile(product):
        return product
    crate = os.path.join(root, "os", "crates", name[len("pai-"):], name + ".service")
    if os.path.isfile(crate):
        return crate
    raise Refused("%s has no unit in os/deploy/product or its crate" % name)


def unit_text(root, name):
    """The unit with its comments dropped and its start line pointed at the trial folder."""
    with open(unit_file(root, name)) as f:
        lines = [line.rstrip("\n") for line in f if not line.startswith("#")]
    start = re.compile(r"^ExecStart=/opt/pai/[a-z0-9-]+/current/%s( |$)" % re.escape(name))
    hits = [i for i, line in enumerate(lines) if start.match(line)]
    if len(hits) != 1:
        raise Refused("%s's unit does not start it from /opt/pai/<part>/current/ exactly once" % name)
    i = hits[0]
    lines[i] = re.sub(r"^ExecStart=/opt/pai/[a-z0-9-]+/current/", "ExecStart=%s/" % BIN, lines[i])
    if any(line == "UNIT" for line in lines):
        raise Refused("%s's unit has a line the script's here-document would end on" % name)
    return "\n".join(lines).strip("\n")


def gained(root, swap):
    """The script's lines that give a swapped program what its product unit gained ([`GAINED`])."""
    cases = []
    for name in swap:
        if name not in GAINED:
            continue
        option, kinds = GAINED[name]
        with open(unit_file(root, name)) as f:
            lines = [line.rstrip("\n") for line in f]
        starts = [line for line in lines if line.startswith("ExecStart=")]
        if len(starts) != 1 or starts[0].count(" %s " % option) != 1:
            raise Refused("%s's unit does not pass %s exactly once" % (name, option))
        args = starts[0][starts[0].index(" %s " % option):]
        more = [line for line in lines if line.startswith(kinds)]
        if "'" in args or any("'" in line for line in more):
            raise Refused("%s's unit has a quote the script can't carry" % name)
        cases.append("      %s) case \"$exec_line\" in *' %s '*) ;; *) exec_line=\"$exec_line\"'%s'; more='%s\n';; esac;;"
                     % (name, option, args, "\n".join(more)))
    return "\n".join(cases + ["      *) ;;"])


def make(artifact, root, swap, new, tools, stop=()):
    stop = list(stop)
    for part, why in (("pai-mind", "the voice on the lamp may not know the bus way"),
                      ("pai-thought", "the voice on the lamp may not say hearing/line")):
        if part in new and "pai-voice" not in swap:
            raise Refused("%s needs pai-voice swapped: %s" % (part, why))
    # A swapped program's helpers go with it, as tools do.
    tools = tools + [h for b in swap for h in HELPERS.get(b, []) if h not in swap + new + tools]
    for name in swap + new + tools + stop:
        if not NAME.fullmatch(name):
            raise Refused("not a program's name: %r" % name)
    names = swap + new + tools
    if len(set(names + stop)) != len(names + stop):
        raise Refused("a program is named twice")
    for name in swap:
        unit_file(root, name)  # a swap reads the lamp's own unit, which the product must have
    with open(TEMPLATE) as f:
        text = f.read()
    tree = ""
    if os.path.isfile(os.path.join(artifact, "TREE")):
        with open(os.path.join(artifact, "TREE")) as f:
            tree = f.read().strip()
    units = ["  cat > $U/%s.service <<'UNIT'\n%s\nUNIT" % (n, unit_text(root, n)) for n in new]
    count = len(names)
    fill = {
        "@SOURCE@": "the artifact of tree %s" % (tree or "unknown"),
        "@COUNT@": WORDS.get(count, str(count)),
        "@SWAP@": " ".join(swap),
        "@NEW@": " ".join(new),
        "@STOP@": " ".join(stop),
        "@TOOLS@": " ".join(tools),
        "@HEAR@": HEAR,
        "@GAINED@": gained(root, swap),
        "@SUMS@": "\n".join(sums(artifact, names)),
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
    p.add_argument("--tools", nargs="*", default=TOOLS, help="carried with no unit")
    p.add_argument("--root", default=ROOT, help="the repo at the artifact's commit (default: this one)")
    p.add_argument("--out", help="write here (default: standard output)")
    args = p.parse_args(argv)
    try:
        text = make(args.artifact, args.root, args.swap, args.new, args.tools, args.stop)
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
