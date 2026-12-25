"""Brain Loop's same_act.py with other answers to the call (written on 25 Dec at 17:13, after its first run: today 24 of 26, doing 23 of 26):
  told  the state in a plain sentence: the act is being done now and goes on by itself while it speaks
  said  the same, and that a mark would begin another act after it"""
import os, sys
s = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "same_act.py")).read(); a = '"doing": lambda name: {"ok": True, "state": "started", "doing": name}}'; assert s.count(a) == 1
s = s.replace(a, '"told": lambda name: {"ok": True, "result": f"Your body is doing {name} now, and goes on with it by itself while you speak."}, "said": lambda name: {"ok": True, "result": f"Your body is doing {name} now, and goes on with it by itself while you speak. A mark in your words begins one more act after it."}}')
exec(compile(s, "same_act.py", "exec"))
