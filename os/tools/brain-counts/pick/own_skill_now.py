"""Quiet 2's own_skill.py (57d4f5f693) on `quiet-2/tasks-request` e638da9495, with its two scenes told otherwise. OWN=path of own_skill.py, HOW=one of:
  handed  `now`, step 1: "handed over just now, it begins by itself" in place of "asked for 0 s ago, not begun yet"
  began   `now`, step 1: what my own "both" had: under way for 1 s, and "1 s ago, your act: … (began …)" among what happened
  early   `asked`, step 1: the person's skill is told as under way already, as if the talk's start were known in the same step
Written on 25 Dec at 18:33, after 6 of 8 and 8 of 8 on the head's own words and before any run of these."""
import os
s = open(os.environ["OWN"]).read(); how = os.environ["HOW"]
def put(a, b):
    global s; assert s.count(a) == 1, (s.count(a), a); s = s.replace(a, b)
if how == "handed": put('"asked for 0 s ago, not begun yet"', '"handed over just now, it begins by itself"')
if how == "began":
    put('if n else "asked for 0 s ago, not begun yet"', 'if n else "for 1 s"')
    put('        if n == 1:\n            past.insert(0, "2 s ago, your act: task be a cat waking up (began, act-it-out, your ask)")', '        if n == 0:\n            past.insert(0, "1 s ago, your act: task be a cat waking up (began, act-it-out, your ask)")')
if how == "early": put('if scene == "asked" and n:', 'if scene == "asked":'); put("for {3 * n - 1} s).\\n\"\n", "for {max(1, 3 * n - 1)} s).\\n\"\n") if s.count("for {3 * n - 1} s).\\n\"\n") == 1 else None
exec(compile(s, os.environ["OWN"], "exec"))
