"""The same list played on two builds, case by case: what was gained, what was lost, and could the lamp be told how long the last talk is over?

    side_by_side.py RUN_WITHOUT RUN_WITH      two folders of night-run.py, each scored by score.py. Ids and seconds only

A case that couldn't be told it on the build that has the fact went another way for another reason: the talk before it, or chance. It counts
for the list's bar as ever, and says nothing about the fact.
"""
import os, re, subprocess, sys


def scored(run):
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "score.py")
    said = subprocess.run([sys.executable, "-I", here, run], stdout=subprocess.PIPE, text=True, check=True).stdout
    return {m[1]: (m[2], m[3]) for m in re.finditer(r"^case: (.*?) \| (.*?) \| (.*)$", said, re.M)}


without, with_it = (scored(run) for run in sys.argv[1:3])
told = lambda one: one[1] not in ("not known", "unknown", "not heard")
both = [name for name in without if name in with_it]
print("played in both: %d" % len(both))
for which, one, other in (("without", without, with_it), ("with", with_it, without)):
    if alone := [name for name in one if name not in other]:
        print("only in the run %s: %s" % (which, ", ".join(alone)))
    if blind := [name for name in one if one[name][1] in ("unknown", "not heard")]:
        print("no evidence of the room or the words in the run %s, %d: %s" % (which, len(blind), ", ".join(blind)))
print("right without %d, with %d; could be told it with: %d, in both runs: %d" % (
    sum(without[n][0] == "right" for n in both), sum(with_it[n][0] == "right" for n in both),
    sum(told(with_it[n]) for n in both), sum(told(with_it[n]) and told(without[n]) for n in both)))
print("| case | without | with | the last talk over, without | with | could be told |\n|---|---|---|---:|---:|---|")
for name in both:
    a, b = without[name], with_it[name]
    if (a[0] == "right") != (b[0] == "right"):
        why = "yes" if told(b) else "no evidence" if b[1] in ("unknown", "not heard") else "no"
        print("| %s | %s | %s | %s | %s | %s |" % (name, a[0], b[0], a[1], b[1], why))
