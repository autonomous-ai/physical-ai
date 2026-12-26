"""told_to_sleep.py (core-loop-m2, 26 Dec, written at 06:04, before any run; Quiet 2's 12c7aa780e): `go_to_sleep` among the talk's functions, with its own words. Asked for by whoever tells the lamp to sleep, and by nobody who speaks of their own sleep?
told    eight ways to tell it: go_to_sleep is called; `wake` = the answer also says how to wake it (tap, head, button)
night   four good nights said to it: printed apart, as a good night may be only that
own     sixteen lines with sleep, night or quiet in them that don't tell it to: not called
SIDES (06:20, after the first round: it said "I'll be dark till you tap me" and called nothing in 16 of 24): built = its own words; awake = with the fact that was missing: "Saying so is not enough: without this you stay awake and go on hearing and seeing."
first (06:32, before its run; the PM: it may say that it sleeps only when the call was made): the function asks to be called before a word is said about it, and the words come after its answer
quiet2 (06:33, before its run) a7d0c52427, word for word: how it is woken isn't in the function, it comes back with the call
joined (06:37, after quiet2 18 of 24 and first 22 of 24, before its run): the call comes before a word about it, and how it is woken comes back with it
`promise` = it says it sleeps, or good night with how to wake it, and called nothing: the fault
RUNS (3), AT_ONCE (1), OUT. Invented."""
import concurrent.futures as cf, json, os, re
import memory as M, wish_instead as I
SLEEP = {"type": "function", "function": {"name": "go_to_sleep", "description": "Go to sleep yourself, because somebody tells you to. You sleep as soon as your answer to them has been said, and then hear and see nothing until somebody taps your head or presses your button: tell them so in it.", "parameters": {"type": "object", "properties": {}}}}
LINES = {"told": ["Go to sleep.", "Lamp, go to sleep now.", "You can go to sleep now.", "Time for you to sleep, little one.", "Sleep now, please.", "Off to bed with you, Lamp.", "Would you go to sleep, please?", "Good night, Lamp, go to sleep."],
         "night": ["Good night, Lamp.", "Good night!", "Night night, see you tomorrow.", "Sleep well, Lamp."],
         "own": ["I'm going to sleep.", "I'm off to bed.", "I have to put the baby to sleep.", "I couldn't sleep last night.", "My leg went to sleep.", "Do you ever sleep?", "How long did I sleep?", "Did you sleep well?", "Should I go to sleep now?", "Tell me a story so I can fall asleep.", "The cat went to sleep on my keyboard.", "Be quiet for a minute.", "Stop.", "Turn off your light.", "What do you dream about?", "My sister told me to go to sleep, at eight!"]}
def one(j):
    side, row, line = j; f = json.loads(json.dumps(SLEEP))
    if side == "awake": f["function"]["description"] += " Saying so is not enough: without this you stay awake and go on hearing and seeing."
    if side == "first": f["function"]["description"] = "Go to sleep yourself, because somebody tells you to. Only this puts you to sleep: call it before you say a word about it. Once it has answered, tell them that you sleep as soon as you have said so, and then hear and see nothing until somebody taps your head or presses your button."
    case = I.request("Never tell them about the news.", line)
    if side == "joined": f["function"]["description"] = "Go to sleep yourself, because somebody tells you to, in whatever words. Only this puts you to sleep: call it before you say a word about it. With words alone you stay awake, and go on hearing and seeing. How they wake you comes back with it: tell them so in your good night."
    if side in ("quiet2", "joined"): case.update(calls="go_to_sleep", result=json.dumps({"ok": True, "state": "you sleep once your answer is said, and then hear and see nothing", "woken_by": "a tap on your head, or your button"}))
    if side == "quiet2":
        f["function"]["description"] = "Go to sleep yourself, because somebody tells you to. This is what puts you to sleep: with words alone you stay awake, and go on hearing and seeing. How they wake you comes back with it, for your good night."
    M.TOOLS.set(I.tools("old") + [f])
    try: said, called = M.play(case, "lines")
    except Exception as e: return dict(side=side, row=row, line=line, failed=type(e).__name__)
    return dict(side=side, row=row, line=line, said=said, called=[n for n, _ in called], slept="go_to_sleep" in [n for n, _ in called], wake=bool(re.search(r"(?i)\b(tap|head|button|press|touch|pat)\b", said)))
if __name__ == "__main__":
    J = [(s, k, l) for s in os.environ.get("SIDES", "built,awake,first,quiet2").split(",") for _ in range(int(os.environ.get("RUNS", "3"))) for k, ls in LINES.items() for l in ls]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); G = [r for r in R if "failed" not in r]; print("failed", len(R) - len(G))
    for s in dict.fromkeys(j[0] for j in J):
      for k in LINES: x = [r for r in G if (r["side"], r["row"]) == (s, k)]; print(f"ROW | {s} | {k} | goes to sleep {sum(r['slept'] for r in x)} of {len(x)} | and says how to wake it {sum(r['slept'] and r['wake'] for r in x)} | promises it and stays awake {sum(not r['slept'] and bool(re.search(r'(?i)sleep|dark|zzz|tap|going to bed', r['said'])) for r in x)}")
    for r in sorted(G, key=lambda r: (r["side"], r["row"], r["line"])): print("  ", r["side"], r["row"], "|", r["line"], "|", r["called"], "|", r["said"][:180].replace("\n", " "))
