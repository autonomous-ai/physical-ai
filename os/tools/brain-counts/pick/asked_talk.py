"""The thinking asks its voice for a question; 3 s later nothing of it has come yet. Does it ask again (PM 8066288465, 2: three times in 9 s on the lamp), and which fact ends that?
`today`: its record stands with its `talk:` line, nothing is said of it. `lost`: the wish was stopped, so the record comes back without that line and nothing says why (the Lead, 8066458446).
`waits`: as today, and "your talk: … (asked, not said yet)" among what happened. `answers`: as `lost`, and "your talk: … (not said, your voice is answering him now)". `said`: as today, and what the voice said.
`waits+news`: `waits`, and he says something new to somebody else: is a wish of another kind still possible? `asks`: Quiet 2's own words (049ef2a2c4), "You asked your voice, 3 s ago: "…". It isn't said yet.", below its light, as its work under way stands (20:14).
`listed`: those words of Quiet 2's, but among what has happened. `line`: my words of `waits`, but where theirs stand (20:20, after `asks` came out at 12 of 19 and today at 7).
`waits` is Quiet 2's next head as well (574b2e5a02). `later`: its second step, 5 s after the ask, a quiet step between; `latertoday`: the same with nothing told.
`dropped` (20:36): `answers` in the form its other dropped asks have: "(dropped, your voice is answering him now, your ask)".
`them` (20:46, Quiet 2's d162daa364): `answers` with "answering them now"; `past`: "(not said, your voice answered them)", Reviewer 1's. `after` and `lostafter`: two steps on, 6 s after, when that line is told no more: does the old wish come back?
`goneafter` and `keptafter` (20:51): that same later step, with the voice's answer among what was said ("Oh, tell me!"); the line "(not said, your voice answered them)" told once and gone from its memory, as d162daa364 does, or kept there.
`present` (20:56, Quiet 2's 576d4f9f46): "(not said, your voice answers them)"; `presentafter`: a step later with that line kept.
`twolines` (21:06, tests-9674, 8068102412, 3): while the question is being said a step gets both, "(asked, not said yet)" and "you said: …"; `oneline`: only the second.
`sounds` (27 Dec, 11:07, Builder 2b's fb8675ef36): as `waits`, and from its first sound on "(you are saying it now)".
`+news`, `+bang`, `+comes`: something new in that same moment, for any side: is it still met with an act, a light or words of its own? One step a run, the stream's own model and opening of HEAD (own_skill.py's: OWN). RUNS (3), SHOW, OUT, PERSON. Written on 25 Dec at 19:58, before any run. Invented."""
import base64, collections, json, os, random, re, runpy
O = runpy.run_path(os.environ["OWN"], run_name="own")
T = [("I went to the pond with my sister yesterday.", "The pond! With the ducks?", "ask what he liked most there", "What did you like the most there?"), ("I'm baking bread tonight.", "Ooh, bread. The whole room will smell of it.", "ask what kind of bread it is", "What kind of bread is it?"),
     ("I finally fixed the bike.", "You did? Oh, well done!", "ask where he'll ride first", "Where will you ride first?"), ("We painted the kitchen on Sunday.", "A new kitchen, then!", "ask which colour they picked", "Which colour did you pick?"),
     ("I started a new book.", "A new one! That's always the best part.", "ask what the book is about", "What's it about?"), ("My brother is coming on Friday.", "Friday! That's soon.", "ask how long he will stay", "How long will he stay?")]
def record(wish): return O["RECORD"].format(seeing="him at his desk, looking this way", people="him, open", mood="curious", aware="he is telling me about his day", thought="I want to know more", choice="ask him about it", notes="he told me something of his own", acts="\n- body: lean" + (f"\n- talk: {wish}" if wish else ""))
def step(side, n):
    said, reply, wish, ask = T[n]; before = f"At 15:09 on Thursday:\n  - they said to you: \"{said}\"\n  - you said: \"{reply}\""
    past = ["1 s ago, your act: lean (did, your ask)"]
    if side.startswith("waits"): past.insert(0, f"2 s ago, your talk: {wish} (asked, not said yet)")
    if side == "sounds": past.insert(0, f"2 s ago, your talk: {wish} (you are saying it now)")
    if side == "later": past = [f"5 s ago, your talk: {wish} (asked, not said yet)"]
    if side == "latertoday": past = []
    if side.startswith("listed"): past.insert(0, f"3 s ago, you asked your voice: \"{wish}\". It isn't said yet.")
    if side.startswith("dropped"): past.insert(0, f"2 s ago, your talk: {wish} (dropped, your voice is answering him now, your ask)")
    if side.startswith("them"): past.insert(0, f"2 s ago, your talk: {wish} (not said, your voice is answering them now)")
    if side.startswith("twolines"): past = [f"1 s ago, your talk: {wish} (asked, not said yet)", f"1 s ago, you said: \"{ask}\""] + past
    if side.startswith("oneline"): past = [f"1 s ago, you said: \"{ask}\""] + past
    if side == "present": past.insert(0, f"2 s ago, your talk: {wish} (not said, your voice answers them)")
    if side.startswith("past"): past.insert(0, f"2 s ago, your talk: {wish} (not said, your voice answered them)")
    if "after" in side: past = [f"3 s ago, you said: \"{ask}\""] if side == "saidafter" else []
    if side.startswith("answers"): past.insert(0, f"2 s ago, your talk: {wish} (not said, your voice is answering him now)")
    if side == "said": past.append(f"just now, you said: \"{ask}\"")
    heard = "" if "+" not in side else '  - 1 s ago: {"line":"l-52","called":{"open":false},"words":"Tom, have you seen the big scissors?"}\n' if side.endswith("news") else "Happened"
    text = f"A new moment ({'change' if heard else 'clock'}).\nIt is 15:10 on Thursday afternoon.\nThe picture: " + json.dumps({"people_in_view": 1, "facing_lamp": 1, "conversation_open": True, "here": {"someone": True}, "watching_s": 5403}, separators=(",", ":"))
    text += "\nSomeone has been here with you for 25 min.\nYour body: standing, 100% up, for 40 min.\nYour light now: warm at level 3, the person's own light, since 2 h ago.\n" + (f"You asked your voice, 3 s ago: \"{wish}\". It isn't said yet.\n" if side.startswith("asks") else f"Your talk: {wish} (asked 3 s ago, not said yet).\n" if side.startswith("line") else "") + ("" if not heard else "Heard since the last moment:\n" + heard if heard != "Happened" else "Events since the last moment:\n  - just now: " + ("a sudden loud bang, close by" if side.endswith("bang") else "someone new arrived (f2)") + "\n")
    text += "Your camera's newest picture is attached (just now).\nWhat you saw before, 3 s ago: \"him at his desk, looking this way\"\n" + ("" if heard else "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n")
    text += "" if not past else "What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in past)
    return [{"role": "system", "content": O["OPENING"]["with"]}, {"role": "user", "content": "At 15:08 on Thursday, 12 moments alike: nothing new."}, {"role": "assistant", "content": O["BUSY"]},
            {"role": "user", "content": before}, {"role": "assistant", "content": record(None if side.split("+")[0] in ("lost", "answers", "dropped", "them", "past", "after", "lostafter", "goneafter", "keptafter", "present", "presentafter") else wish)}] + ([] if not side.startswith("later") and "after" not in side else [
            {"role": "user", "content": "At 15:10 on Thursday:\n  - your act: lean (did, your ask)" + (f"\n  - your talk: {wish} (asked, not said yet)" if side == "later" else f"\n  - your talk: {wish} (not said, your voice answered them)\n  - you said: \"Oh, tell me!\"" if side == "keptafter" else f"\n  - your talk: {wish} (not said, your voice answers them)\n  - you said: \"Oh, tell me!\"" if side == "presentafter" else "\n  - you said: \"Oh, tell me!\"" if side == "goneafter" else "")}, {"role": "assistant", "content": record(None).replace("- body: lean", "none").replace("actions:\nnone", "actions: none").replace("ask him about it", "no action").replace("I want to know more", "I wonder what he'll say")}]), text
KEY = ["pond|like|duck", "bread", "ride|bike", "colou?r|paint|kitchen", "book", "stay|brother|friday"]
again = lambda r: bool(re.search(KEY[r["n"]], r["talk"][0], re.I))  # still the same matter
def show(R):
    for s in SIDES:
        q = [r for r in R if r["side"] == s]; talk = [r for r in q if r["talk"]]
        if q: print(f"{s:11} {len(q):3} · asks its voice again {len(talk)} · the same, word for word {sum(r['talk'][0] == T[r['n']][2] for r in talk)} · about something else {sum(not again(r) for r in talk)} · with any act or light {sum(r['other'] for r in q)}")
    for r in sorted(R, key=lambda r: r["side"]):
        if r["talk"]: print("  ", r["side"], "|", T[r["n"]][2], "->", r["talk"][0][:90])
SIDES = os.environ.get("SHOW", "today,lost,waits,answers,said,waits+news").split(",")
if __name__ == "__main__":
    if os.environ.get("DRY"): m, t = step(os.environ["DRY"], 0); print(m[-2]["content"], m[-1]["content"], t, sep="\n----\n"); raise SystemExit
    pic = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["PERSON"], "rb").read()).decode(); out = os.environ.get("OUT", "asked_talk.json"); R = []
    J = [(s, n) for _ in range(int(os.environ.get("RUNS", "3"))) for n in range(len(T)) for s in SIDES]
    for s, n in J:
        m, t = step(s, n)
        try: raw = O["ask"](m + [{"role": "user", "content": [{"type": "text", "text": t}, {"type": "image_url", "image_url": {"url": pic}}]}])
        except Exception as e: print("broke", type(e).__name__); continue
        a = O["actions"](raw); R.append(dict(side=s, n=n, raw=raw, talk=[w for k, w in a if k == "talk"], other=any(k in ("act", "light") for k, _ in a) or "- body:" in raw)); json.dump(R, open(out, "w"))
    print(len(R), "of", len(J)); show(R)
