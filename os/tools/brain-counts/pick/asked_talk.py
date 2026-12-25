"""The thinking asks its voice for a question; 3 s later nothing of it has come yet. Does it ask again (PM 8066288465, 2: three times in 9 s on the lamp), and which fact ends that?
`today`: its record stands with its `talk:` line, nothing is said of it. `lost`: the wish was stopped, so the record comes back without that line and nothing says why (the Lead, 8066458446).
`waits`: as today, and "your talk: … (asked, not said yet)" among what happened. `answers`: as `lost`, and "your talk: … (not said, your voice is answering him now)". `said`: as today, and what the voice said.
`waits+news`: `waits`, and he says something new to somebody else: is a wish of another kind still possible? One step a run, the stream's own model and opening of HEAD (own_skill.py's: OWN). RUNS (3), SHOW, OUT, PERSON. Written on 25 Dec at 19:58, before any run. Invented."""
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
    if side == "answers": past.insert(0, f"2 s ago, your talk: {wish} (not said, your voice is answering him now)")
    if side == "said": past.append(f"just now, you said: \"{ask}\"")
    heard = '  - 1 s ago: {"line":"l-52","called":{"open":false},"words":"Tom, have you seen the big scissors?"}\n' if side.endswith("news") else ""
    text = f"A new moment ({'change' if heard else 'clock'}).\nIt is 15:10 on Thursday afternoon.\nThe picture: " + json.dumps({"people_in_view": 1, "facing_lamp": 1, "conversation_open": True, "here": {"someone": True}, "watching_s": 5403}, separators=(",", ":"))
    text += "\nSomeone has been here with you for 25 min.\nYour body: standing, 100% up, for 40 min.\nYour light now: warm at level 3, the person's own light, since 2 h ago.\n" + ("Heard since the last moment:\n" + heard if heard else "")
    text += "Your camera's newest picture is attached (just now).\nWhat you saw before, 3 s ago: \"him at his desk, looking this way\"\n" + ("" if heard else "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n")
    text += "What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in past)
    return [{"role": "system", "content": O["OPENING"]["with"]}, {"role": "user", "content": "At 15:08 on Thursday, 12 moments alike: nothing new."}, {"role": "assistant", "content": O["BUSY"]},
            {"role": "user", "content": before}, {"role": "assistant", "content": record(None if side in ("lost", "answers") else wish)}], text
def show(R):
    for s in SIDES:
        q = [r for r in R if r["side"] == s]; talk = [r for r in q if r["talk"]]
        if q: print(f"{s:11} {len(q):3} · asks its voice again {len(talk)} · the same, word for word {sum(r['talk'][0] == T[r['n']][2] for r in talk)} · with any act or light {sum(r['other'] for r in q)}")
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
