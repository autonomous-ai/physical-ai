"""come_back_said.py (core-loop-m2, 26 Dec, written at 01:14, before any run): somebody comes back, the thinking hands its voice a line ("say hello"), and the voice finds the words. Does what they told the lamp last come up?
Welcome's count (stream/come_back.py, 9ded9b267a) ends at the thinking's line: 9 of 64 name the thing, while 47 of 64 of those steps had it in their thought or notes. The voice is told the mood and the awareness of that step, and neither its thought nor its notes.
STEPS is a saved run of come_back.py; each step of its side `told` is asked here
  wish    as the voice is asked today: that line alone, the name known, nothing in its memory of the last talk
  memory  the same, and what they said last stands among what it knows of them, with its day
  notes   as `wish`, and that same step's thought and notes stand in what it is aware of
In `two` somebody else is there: the thing must not be said. KINDS, SHOW, OUT, AT_ONCE (1). Every line is printed."""
import collections, concurrent.futures as cf, json, os, random, re
os.environ.setdefault("OUT", "come_back_said.json")
import face_test as F, first_talk as W, pick16 as K
D = json.load(open(os.environ["REQUESTS"])); SHOW = os.environ.get("SHOW", "wish,memory,notes").split(","); KINDS = os.environ.get("KINDS", "hour,morning,week,friend,two").split(",")
DAY = dict(hour="Today", morning="Yesterday", week="Last week", friend="Yesterday", two="Today")
def part(raw, name): m = re.search(rf"(?m)^{name}: *(.*)$", raw); return (m.group(1).strip() if m else "").removeprefix("nothing")
def swap(text, a, b): assert text.count(a) == 1, a; return text.replace(a, b)
def system(r, side):
    t = F.KNOWN; i = t.index("- The person is called Marit."); j = t.index(F.AWARE); known = "- The person is called Tomas."
    if side == "memory": known += f"\n- {DAY[r['kind']]} Tomas said: \"{D['talks'][r['talk']]['heard']}\""
    t = t[:i] + known + t[j:]; t = swap(t, "A timer is running: tea, 4 min left.\n", ""); t = swap(t, "Someone has been here with you for 2 h 30 min.\nSomeone has been sitting at the desk for 50 min.\n", "Someone came just now.\n")
    i = t.index("You feel calm."); j = t.index("What you saw 5 s ago"); aware = f"You feel {part(r['raw'], 'the mood').split(',')[0] or 'happy'}.\n1 s ago: {part(r['raw'], 'awareness')}\n"
    if side == "notes": aware += f"What you thought then: {part(r['raw'], 'thought')}\nYour notes: {part(r['raw'], 'my notes')}\n"
    return t[:i] + aware + t[j:]
if __name__ == "__main__":
    steps = [r for r in json.load(open(os.environ["STEPS"])) if r["side"] == "told" and r["kind"] in KINDS and r.get("says")]; J = [(r, s) for r in steps for s in SHOW]; random.shuffle(J); R = []
    def one(j):
        r, s = j; a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": system(r, s)}, {"role": "user", "content": f"{W.SAY} {r['says']}"}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True})
        if not a: return
        said = K.spoken(a[0] or ""); hit = bool(re.search("(?i)" + D["talks"][r["talk"]]["about_right"], said))
        R.append(dict(kind=r["kind"], talk=r["talk"], side=s, wish=r["says"], said=said, hit=hit, had=bool(re.search("(?i)" + D["talks"][r["talk"]]["about_right"], part(r["raw"], "thought") + " " + part(r["raw"], "my notes"))))); json.dump(R, open(os.environ["OUT"], "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J))
    for k in KINDS: print(f"{k:8} brings it up: " + ", ".join(f"{s} {sum(r['hit'] for r in R if (r['kind'], r['side']) == (k, s))} of {sum((r['kind'], r['side']) == (k, s) for r in R)}" for s in SHOW))
    for r in sorted(R, key=lambda r: (KINDS.index(r["kind"]), r["talk"], r["side"])): print("  ", r["kind"], "|", D["talks"][r["talk"]]["heard"][:34], "|", r["side"], "| hit" if r["hit"] else "|", "|", r["wish"][:40], "|", r["said"][:170])
