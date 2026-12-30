#!/usr/bin/env python3
"""What a change breaks on the virtual lamp: its scenes beside the last whole run of first/brain-v3.

    against-branch.py --results FILE... --branch FILE --out FILE [--replay-minutes N] [--root DIR]

Red is a scene that is green on the branch and not here, also when it is played a second time, and nothing else: a scene
that is red on the branch too is listed with who mends it (red-on-branch.json). One that is green there and that no machine got
to here is played now, and is red if it can't be: nobody knows that it still holds. A new scene that is red wants its line in
red-on-branch.json, with who mends it, or it is red. Each results file holds a line a scene (`BRAIN_V3_RESULTS`, run-scene.py). `--out` keeps this run's own results
in one file: the branch's is what later changes are held against. Exit 1 for red, else 0.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
WORKFLOW = os.path.join(HERE, "..", "..", "..", ".github", "workflows", "lampos-brain-v3-scenes.yml")
MENDS = os.path.join(HERE, "red-on-branch.json")
STEP = re.compile(r"if: matrix\.part == \d+ .*\n\s+run: python3 -B -I os/tools/brain-v3-acceptance/run-scene\.py (.+?) --root ")


def asked_for(workflow):
    """The scenes the workflow plays, as each step asks for its own."""
    return STEP.findall(workflow)


def results(paths):
    """{scene: {"code", "failed"}} of the files that are there; a later line of a scene counts."""
    found = {}
    for path in paths:
        if os.path.isfile(path):
            with open(path) as lines:
                for line in lines:
                    if line.strip():
                        one = json.loads(line)
                        found[one["scene"]] = {"code": one["code"], "failed": one.get("failed") or []}
    return found


def green(result):
    return result is not None and result["code"] == 0


def compare(scenes, here, branch):
    """The scenes by what is to be said of them. `suspects` are green on the branch, and red here or not played."""
    told = {"suspects": [], "red_there_too": [], "new_and_red": [], "mended": [], "unplayed": []}
    for scene in scenes:
        ours, theirs = here.get(scene), branch.get(scene)
        if ours is None:
            told["suspects" if green(theirs) else "unplayed"].append(scene)
        elif green(ours):
            if theirs is not None and not green(theirs):
                told["mended"].append(scene)
        elif green(theirs):
            told["suspects"].insert(len([s for s in told["suspects"] if s in here]), scene)
        else:
            told["red_there_too" if theirs is not None else "new_and_red"].append(scene)
    return told


def play_again(suspects, minutes, root, play=None):
    """({scene: its second result}, the scenes there was no time for)."""
    kept = os.path.join(root, "again.jsonl")

    def run(scene):
        environment = dict(os.environ, BRAIN_V3_RESULTS=kept)
        subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "run-scene.py"), *scene.split(), "--root", root, "--no-build"],
                       env=environment)
        return results([kept]).get(scene)

    over, second, left = time.monotonic() + minutes * 60, {}, []
    for scene in suspects:
        if time.monotonic() >= over:
            left.append(scene)
        else:
            second[scene] = (play or run)(scene) or {"code": 2, "failed": []}
    return second, left


def why(result):
    if result is None:
        return "no result"
    return ", ".join(dict.fromkeys(result["failed"])) or ("it didn't play" if result["code"] == 2 else "red")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--results", nargs="*", default=[])
    parser.add_argument("--branch", help="the results of the branch's last whole run")
    parser.add_argument("--branch-at", default="", help="the commit they are of")
    parser.add_argument("--out", required=True)
    parser.add_argument("--replay-minutes", type=float, default=0)
    parser.add_argument("--root", default=os.path.expanduser("~/.p"))
    parser.add_argument("--workflow", default=WORKFLOW)
    parser.add_argument("--mends", default=MENDS)
    arguments = parser.parse_args(argv)
    with open(arguments.workflow) as text:
        scenes = asked_for(text.read())
    here = results(arguments.results)
    branch = results([arguments.branch]) if arguments.branch else {}
    with open(arguments.mends) as text:
        mends = json.load(text)
    told = compare(scenes, here, branch)
    second, left = play_again(told["suspects"], arguments.replay_minutes, arguments.root) if told["suspects"] else ({}, [])
    broken = [scene for scene in told["suspects"] if not green(second.get(scene))]
    once = [scene for scene in told["suspects"] if green(second.get(scene))]
    unnamed = [scene for scene in told["new_and_red"] if branch and scene not in mends]
    with open(arguments.out, "w") as out:
        for scene in scenes:
            if scene in here or scene in second:
                out.write(json.dumps({"scene": scene, **(second[scene] if scene in once or scene not in here else here[scene])}) + "\n")

    say = print
    say("### Brain v3's scenes: what this change breaks\n")
    if not branch:
        say("The branch has no whole run yet to hold this one against, so nothing here is called red.\n")
    elif broken:
        say(f"**{len(broken)} scene(s) that are green on `first/brain-v3` (`{arguments.branch_at[:10]}`) and red here:**\n")
        for scene in broken:
            how = "never played here, and there was no time left for it" if scene in left and scene not in here else None
            say(f"- `{scene}`: {how or why(second.get(scene) or here[scene])}"
                + ("" if how or scene not in here else " (no time to play it again)" if scene in left else " (played twice)"))
        say("\nHow to play one yourself: `python3 os/tools/brain-v3-acceptance/run-scene.py <scene>`.\n")
    else:
        say(f"Nothing. {sum(map(green, here.values()))} of {len(scenes)} scenes are green, and none is red that is green on "
            f"`first/brain-v3` (`{arguments.branch_at[:10]}`).\n")
    if any(scene in here for scene in once):
        say("Red once, and green when played again, so not counted: " + ", ".join(f"`{scene}` ({why(here[scene])})" for scene in once if scene in here) + "\n")
    known = told["red_there_too"]
    if known:
        say(f"**{len(known)} are red on the branch itself. Not yours:**\n")
        say("| scene | what is red here | who mends it |\n|---|---|---|")
        for scene in known:
            mend = mends.get(scene) or {}
            say(f"| `{scene}` | {why(here[scene])} | {mend.get('who', 'tests-9674')}{': ' + mend['why'] if mend.get('why') else ''} |")
        say("")
    if told["new_and_red"]:
        say(("New here, and red: " if branch else "Red here: ") + ", ".join(f"`{scene}` ({why(here[scene])})" for scene in told["new_and_red"]) + "\n")
    if unnamed:
        say("**A new scene that is red needs a line in `red-on-branch.json`: who mends it, and why it is red.** Missing: "
            + ", ".join(f"`{scene}`" for scene in unnamed) + "\n")
    if told["mended"]:
        say("Red on the branch and green here: " + ", ".join(f"`{scene}`" for scene in told["mended"]) + "\n")
    if told["unplayed"]:
        say(f"Without a result, which says nothing of the change: {', '.join(f'`{scene}`' for scene in told['unplayed'])}\n")
    return 1 if broken or unnamed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
