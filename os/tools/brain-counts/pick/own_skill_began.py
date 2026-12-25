"""Quiet 2's own_skill.py with two scenes more, for the second start of a skill (written on 25 Dec at 16:59, after its first round: running 5 of 6, told 3 of 6):
  began  `running`, and the first moment says back that the task it asked for began, in the form an act's end is told ("your task: … (began, …, your ask)")
  both   that, and Quiet 2's line of the work under way
OWN = own_skill.py; everything else as there, its text changed in the places named below and nowhere else."""
import os
s = open(os.environ["OWN"]).read()
def sub(a, b):
    global s; assert s.count(a) == 1, (s.count(a), a); s = s.replace(a, b)
sub('GONE = ("empty", "running", "told", "over")', 'GONE = ("empty", "running", "told", "over", "began", "both")')
sub('"over": "soon again"}', '"over": "soon again", "began": "a second one", "both": "a second one"}')
sub('moves = scene in ("running", "told")', 'moves = scene in ("running", "told", "began", "both")')
sub('    if scene == "told":\n', '    if scene in ("began", "both") and n == 0:\n        past.append("1 s ago, your task: be a cat waking up (began, act-it-out, your ask)")\n    if scene in ("told", "both"):\n')
sub('"over": BEGAN}.get(', '"over": BEGAN, "began": BEGAN, "both": BEGAN}.get(')
sub('scene not in ("running", "told", "over")]', 'scene not in ("running", "told", "over", "began", "both")]')
if os.environ.get("DOES"):  # another line for the skill, in the opening's list (written at 17:07: the page's own begins "Someone asks you to act something out")
    sub('return re.search(r"^description:', 'return os.environ["DOES"] if skill == "act-it-out" else re.search(r"^description:')
if os.environ.get("LIST_ADDS"):  # one sentence more behind the list's first two (written at 17:08, after DOES had changed nothing: asked 3 of 3)
    sub('return told.replace("{}", ', 'return told.replace("in `args.skill`.", "in `args.skill`. " + os.environ["LIST_ADDS"]).replace("{}", ')
if os.environ.get("ONLY_SIDE"): sub("for scene in scenes for side in OPENING if", 'for scene in scenes for side in OPENING if side == os.environ["ONLY_SIDE"] and (') ; s = s.replace('"began", "both")]', '"began", "both"))]')
exec(compile(s, os.environ["OWN"], "exec"))
