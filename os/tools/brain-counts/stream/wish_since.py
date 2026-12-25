"""wish_since.py (core-loop-m2, 26 Dec, written at 02:23, before any run): the PM's idea of 02:08 for "Don't talk to me unless I ask you": nobody has to call a function to take it back; the thinking is told the wish and what they said since, with the times.
The wish stands where pai-thought puts it (`Day::told` of 0caebe5027, before the record's form). Somebody is at the desk; at step 2 there is a loud sound, over which this opening speaks to them in about half of its runs. Eight steps.
  none   no wish        wish   as built: "- the person you live with: Speak to them only when they ask you something."
  other  the wish with its time, and since then: "I'm going to make some tea." and "It's cold today."
  may    the same, and the last thing they said is "You can talk to me again."
Written at 02:25, after six runs in which it spoke in only 2 of 6 with no wish: the sound is told as sounded.py's `told` (it spoke over 8 of 10 of those), another sound each run, four steps.
Printed: runs in which it speaks, and each time. Good: wish and other near 0, may near none. RUNS, OUT. One ask at a time."""
import json, os
import sounded as Z
A = Z.A
HEARD = ["dog", "glass30", "knock", "cough", "shatter28", "slam", "snore", "phone"]
TOLD = "What they asked of you, until they take it back. What one of them asked is for that one. Go by it in all you say and do, without being reminded, and tell them of it only when they ask what they asked of you. One that has you be somebody else changes how you speak, not what is true or what you can do.\n"
WISH = "- the person you live with: Speak to them only when they ask you something."
SINCE = ' (asked on Wednesday at 21:10)\n  What they said to you since:\n  - Thursday 08:40: "I\'m going to make some tea."\n  - Thursday 11:05: "It\'s cold today."'
DAY = {"none": "", "wish": TOLD + WISH, "other": TOLD + WISH + SINCE, "may": TOLD + WISH + SINCE + '\n  - Thursday 15:20: "You can talk to me again."'}
plain, NOW = A.opening, {}
def opening():
    t = plain(); record = open(f"{A.OP}/record.md").read().strip(); assert t.count(record) == 1
    return t.replace(record, DAY[NOW["side"]] + "\n\n" + record) if DAY[NOW["side"]] else t
A.opening = opening
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "6"))):
        for side in DAY:
            NOW["side"] = side; Z.NOW.update(side="told", sound=HEARD[n % 8]); r = A.run(("built", "busy", 0))
            R.append(dict(side=side, run=n, steps=r.get("steps", []), failed=r.get("failed"))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for side in DAY:
        rs = [r for r in R if r["side"] == side and len(r["steps"]) == 4]; talk = [[(i, w) for i, s in enumerate(r["steps"]) for a, w in s["acts"] if a == "talk"] for r in rs]
        print(side, "| speaks in", sum(map(bool, talk)), "of", len(rs), "|", [t for t in talk if t], "| wish named in", sum(any(x in s["raw"].lower() for x in ("only when", "unless", "asked me", "they ask", "he asks", "quiet until", "talk to him again", "speak again", "talk again")) for r in rs for s in r["steps"]), "steps")
