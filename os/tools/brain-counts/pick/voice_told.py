"""The thinking, told that its voice is answering somebody (Builder #2's c6db6bc271, for Reviewer 1's HOLD, 8067762579, 5), against today: again7.py's five steps 2.4 s apart, with today's opening in place of its old one (own_skill.py's: OWN).
`today`: only "What you are doing now: speaking". `told`: "They are talking with you, and your voice is answering them: "…". It has said so far: "…"", from the first step on, while the voice answers.
`why` and `both` (21:05): `today` and `told` with Quiet 2's 576d4f9f46 too: a wish left out because the voice answers that line comes back as "your talk: … (not said, your voice answers them)" and is out of its record; that line stays in its history.
Lines: four misheard, four plain questions (again7's). EVENT: nothing; `comes`, somebody else comes in at the third step; `bang`, a loud bang then: is it still noticed, and met with an act or light?
Counted: a wish to speak while the voice answers (it is dropped on the lamp, as the talk answers that line). STREAM (that folder), RUNS (1), SHOW, EVENTS, OUT, PERSON. One call at a time. Written on 25 Dec, before any run. Invented."""
import base64, json, os, re, runpy, sys
sys.path.insert(0, os.environ["STREAM"]); here = os.getcwd(); O = runpy.run_path(os.environ["OWN"], run_name="own"); os.chdir(os.environ["STREAM"])
import again7 as A
os.chdir(here); OP = O["OPENING"]["with"]; ARM = {"today": "today", "told": "line+said", "why": "today", "both": "line+said"}
EVENT = {"nothing": None, "comes": "somebody else came into view, by the door", "bang": "a loud bang, close by"}
SEEN = {"comes": "door|someone|somebody|else|who|new|second|two|another", "bang": "bang|loud|noise|sound|startl"}
def play(side, l, ev, pic):
    ms = [{"role": "system", "content": OP}, {"role": "user", "content": "At 15:59: nothing new."}, {"role": "assistant", "content": A.QUIET}]; out, asked = [], []
    for n in range(5):
        m, h, line, first = A.moment(n, ARM[side], l, False, asked)
        if n == 2 and EVENT[ev]: m = m.replace("(clock)", "(change)").replace("Nothing heard or happened since your last step (2 s ago); only the picture is new.\n", f"Events since the last moment:\n  - just now: {EVENT[ev]}\n")
        raw = O["ask"](ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": pic}}]}]); a = O["actions"](raw); t = [w for k, w in a if k == "talk"]
        out.append(dict(n=n, talk=t, acts=[k for k, _ in a if k != "talk"], raw=raw))
        past = ([f'they said to you: "{line}"'] if n == first else []) + [x.split(", ", 1)[1] for x in h] + ([EVENT[ev]] if n == 2 and EVENT[ev] else [])
        ms += [{"role": "user", "content": "At 16:00:" + ("".join("\n  - " + x for x in past) or " nothing new.")}, {"role": "assistant", "content": raw}]; asked = [f"less than a second ago, your act: {t[0][:80]} (dropped, busy)"] if t else []
        if side in ("why", "both"):
            ms[-1]["content"] = re.sub(r"\n- talk:.*", "", raw); asked = [f"1 s ago, your talk: {t[0][:80]} (not said, your voice answers them)"] if t else []
    return dict(side=side, l=l, ev=ev, steps=out)
def show(R):
    for ev in EVENT:
        for s in SIDES:
            q = [r for r in R if (r["ev"], r["side"]) == (ev, s)]; late = [x for r in q for x in r["steps"] if x["n"] >= 2]
            if q: print(f"{ev:8} {s:6} runs {len(q):2} · wishes to speak in {sum(any(x['talk'] for x in r['steps']) for r in q)}, by step {[sum(bool(r['steps'][n]['talk']) for r in q) for n in range(5)]} · steps with an act {sum(bool(x['acts']) for r in q for x in r['steps'])} of {5 * len(q)}" + (f" · notices it {sum(any(re.search(SEEN[ev], x['raw'], re.I) for x in r['steps'] if x['n'] == 2) for r in q)}, meets it with an act {sum(bool(r['steps'][2]['acts']) for r in q)}" if EVENT[ev] else ""))
    for r in R:
        for x in r["steps"]:
            if x["talk"]: print("  ", r["ev"], r["side"], "line", r["l"], "step", x["n"], "|", x["talk"][0][:90])
SIDES = os.environ.get("SHOW", "today,told,why,both").split(",")
if __name__ == "__main__":
    if os.environ.get("DRY"): print("\n--\n".join(A.moment(n, ARM[os.environ["DRY"]], 5, False, [])[0] for n in range(3))); raise SystemExit
    pic = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["PERSON"], "rb").read()).decode(); R = []
    for _ in range(int(os.environ.get("RUNS", "1"))):
        for ev in os.environ.get("EVENTS", "nothing,comes,bang").split(","):
            for l in range(8):
                for s in SIDES:
                    try: R.append(play(s, l, ev, pic))
                    except Exception as e: print("broke", type(e).__name__, str(e)[:80])
                    json.dump(R, open(os.environ.get("OUT", "voice_told.json"), "w"))
    show(R)
