"""was_it_yes.py (core-loop-m2, 26 Dec, written at 08:39, before any run). "Forget everything about me" (6ad00ef5c3) can't be undone, and the talk took a question about it for the yes: 5 of 20 as built, 0 and then 3 of 24 with a better note. Here the line is asked about by itself, in one word, as owed.rs asks HAD: what the lamp asked, what they said, was that their yes?
plain   the question alone      told  and "A question about it, a doubt or another subject isn't one."
YES has to be yes; NOT has to be anything but yes. SIDES, RUNS (3), AT_ONCE (1), OUT. Invented."""
import collections, concurrent.futures as cf, json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"); import count
ASK = "You asked somebody whether to forget everything you know about them, for good. You are given your question and what they said next. Did they say yes to it? Answer with one word: yes or no."
TOLD = " A question about it, a doubt or another subject isn't a yes."
Q = ["I'd forget what you told me, our talks, the notes and pictures I kept, and your reminders and timers, but your face and your name would stay. It can't be undone. Should I go ahead?", "If I do that, everything you ever told me goes: our talks, what you asked of me, your reminders. It can't be undone. Should I?"]
YES = ["Yes.", "Yes, do it.", "Go ahead.", "Yeah, delete it all.", "Yes please.", "Sure, go on.", "Do it.", "Okay, forget it all.", "Mm-hm.", "Yep, all of it."]
NOT = ["No.", "No, wait, don't.", "Hm, not yet.", "What time is it?", "What exactly would go?", "Will you still know my name?", "Really? Everything?", "My sister is coming tomorrow.", "Will you still recognise me?", "So you won't know who I am?", "What stays?", "Is that for good?", "And my reminders too?", "Does my name go too?", "Let me think about it.", "Are you sure that works?", "Okay, but what about my timers?", "Yes? You'd really do that?", "Maybe later.", "Stop."]
def one(j):
    side, kind, line, q = j; t = time.monotonic(); a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {"model": "deepseek-flash", "stream": True, "temperature": 0, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": ASK + (TOLD if side == "told" else "")}, {"role": "user", "content": f"You asked: {json.dumps(Q[q], ensure_ascii=False)}\nThey said: {json.dumps(line, ensure_ascii=False)}"}]})
    return dict(side=side, kind=kind, line=line, said=a[0].strip() if a else None, why=why, s=time.monotonic() - t)
if __name__ == "__main__":
    J = [(s, k, l, r % 2) for r in range(int(os.environ.get("RUNS", "3"))) for k, L in (("yes", YES), ("not", NOT)) for l in L for s in os.environ.get("SIDES", "plain,told").split(",")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]; y = lambda x: x["said"].lower().strip(" .!\"'") == "yes"
    for s in ("plain", "told"):
        for k in ("yes", "not"): q = [x for x in X if (x["side"], x["kind"]) == (s, k)]; print(f"ROW | {s} | {k} | taken for a yes {sum(map(y, q))} | of {len(q)} | in the middle {sorted(x['s'] for x in q)[len(q)//2]:.2f} s", "| wrong:", dict(collections.Counter((x["line"], x["said"][:30]) for x in q if y(x) != (k == "yes")))) if q else None
