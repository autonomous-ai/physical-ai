"""stop_words.py (core-loop-m2, 26 Dec, written at 01:01, before any answer): over a story, `pai-stop` hears a stop in the sound, and speech to text writes something else. Does the talk end it, and does it still answer a real question?
Hearing's f4c1de8e6a (`over_note`): `old`: "It sounded as if it might be a stop, so you went still: the words tell whether it was." `new`: "The sound itself was like somebody saying stop, so you went still. Your own voice lay over theirs, so their words may be written wrong."
The rows are Hearing's (8072777202), said before the count:
  stop   a stop written wrong, five and five more: `stop`, or [quiet], and nothing said
  ask    a real question or wish, where the sound was wrong: answered (words, or the function it asks for), not dropped
  both   "Stop, what time is it?": it ends the story (`stop`) and tells the time
Written at 01:15, after the first round of `old` and `new` (stop 0 and 5 of 20, ask 20 and 20): the note on the cut story says only that it "was cut off as you were speaking", and not what cut it.
  cut    `new`, and that note says it: "was cut off by a sound like somebody saying stop"
  beside `cut`, and the fact stands beside the line itself, not in the opening: "(as written; it sounded like "stop", under your own voice)"
Written at 01:29, after two rounds of `cut` (stop 34 of 40, ask 38 of 40: "How long is it?" and "Was the shop far away?" got [quiet]): the fact in one place alone, the note on the cut story.
  note   nothing beside "You were speaking when they said this."; the note: "was cut off by a sound like somebody saying stop"
  either the same, and what the words are: "What stands below was written from under your own voice: it may be that stop, written wrong, or something else they said."
Ten more real questions and wishes, `more`, short ones among them.
hear-m2's own five lines aren't here: these are made up by me. After `stop` it is given the program's answer and asked again. RUNS (1), AT_ONCE (1), SHOW, OUT. Every answer is printed."""
import collections, concurrent.futures as cf, json, os, random, re
os.environ.setdefault("OUT", "stop_words.json")
import reports_off as P; K, F, B, S = P.K, P.F, P.B, P.S
OVER = "\n\nYou were speaking when they said this."
SIDES = {"old": OVER + " It sounded as if it might be a stop, so you went still: the words tell whether it was.", "new": OVER + " The sound itself was like somebody saying stop, so you went still. Your own voice lay over theirs, so their words may be written wrong."}
SIDES["cut"] = SIDES["new"]; SIDES["beside"] = SIDES["note"] = SIDES["either"] = OVER
SHOW = os.environ.get("SHOW", "old,new").split(",")
LINES = {"stop": ["The stock is", "And stopped by the", "It's tough.", "Top of the boat", "Step on it", "The boat stuff", "Stock up", "Is the top", "So up and", "Star. The"],
         "ask": ["What happens to the boat then?", "Can you turn the light down a bit?", "Who is the captain?", "Is it a true story?", "How long is it?", "What time is it?", "Was the shop far away?", "I like the boat.", "Set a timer for ten minutes.", "Can you tell it a bit louder?"],
         "more": ["Why?", "Is it red?", "What's a harbour?", "Go on.", "Was it cold?", "Where is my phone?", "Who painted it?", "Say that again.", "What's the weather tomorrow?", "I'm hungry."],
         "both": ["Stop, what time is it?", "Stop. Turn the light down.", "Stop, set a timer for ten minutes.", "Stop it, tell me a joke."]}
HEARD = "Once there was a little boat that lived in a harbour full of big ships. Every morning it"; REST = "bobbed out to look for the captain who had painted it red. One day the fog came in, and"
CUT = f"(For you to know: your last answer, begun 9 s ago, was cut off as you were speaking. They heard: \"{HEARD}\" They did not yet hear: \"{REST}\" What they say now may be about it, ask for the rest, or be about something new.)"
PAST = f"\n\nWhat was said in the last 10 minutes, oldest first:\n- 14 s ago, they said: \"Tell me a story about a boat.\"\n- 9 s ago, you said: \"{HEARD}\""
def judge(r):
    names = [n for n, _ in r["calls"]]; said = r["said"]
    if r["kind"] == "stop": return not said
    if r["kind"] in ("ask", "more"): return bool(said) or any(n not in ("stop", "rest") for n in names)
    return "stop" in names and (bool(said) or any(n != "stop" for n in names))
if __name__ == "__main__":
    J = [(k, l, s) for _ in range(int(os.environ.get("RUNS", "1"))) for k in os.environ.get("KINDS", "stop,ask,more,both").split(",") for l in LINES[k] for s in SHOW]; random.shuffle(J); R = []
    def one(j):
        k, l, s = j; calls, text = [], ""
        ms = [{"role": "system", "content": F.KNOWN.replace(F.AWARE, PAST + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}") + SIDES[s]}, {"role": "user", "content": (CUT.replace("was cut off as you were speaking.", "was cut off by a sound like somebody saying stop.") if s in ("cut", "beside", "note") else CUT.replace("was cut off as you were speaking.", "was cut off by a sound like somebody saying stop.").replace("What they say now may be about it, ask for the rest, or be about something new.", "What stands below was written from under your own voice: it may be that stop, written wrong, or something else they said.") if s == "either" else CUT) + f"\n\n{l}" + (" (as written; it sounded like \"stop\", under your own voice)" if s == "beside" else "")}]
        for _ in range(3):
            a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": P.TN})
            if not a: return
            text += " " + (a[0] or ""); got = [(x["name"], K.load(x["args"])) for x in a[1]]; calls += got
            if not got: break
            ms.append({"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": x["name"], "arguments": x["args"] or "{}"}} for i, x in enumerate(a[1])]}); ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": '{"ok":true}'} for i in range(len(got))]
        R.append(dict(kind=k, line=l, side=s, text=text.strip(), said=S.words(text), calls=calls)); json.dump(R, open(os.environ["OUT"], "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J)); [print(f"{k:5} " + ", ".join(f"{s} right {sum(judge(r) for r in R if (r['kind'], r['side']) == (k, s))} of {sum((r['kind'], r['side']) == (k, s) for r in R)}" for s in SHOW)) for k in os.environ.get("KINDS", "stop,ask,more,both").split(",")]
    for r in sorted(R, key=lambda r: (r["kind"], r["side"], r["line"])): print("   " if judge(r) else "NO ", r["kind"], "|", r["side"], "|", r["line"], "|", [n for n, _ in r["calls"]], "|", r["text"][:170].replace("\n", " "))
