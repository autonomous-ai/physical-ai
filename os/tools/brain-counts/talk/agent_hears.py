"""agent_hears.py (core-loop-m2, 26 Dec, 10:47, after agent_asks round one: "Yep." got "Okay, sending it now!" and no call, 4 of 10; a no was never brought, 10 of 10). The missing fact: the agent doesn't hear the person. Where should it stand?
built   as fb9a910aea      line   in the waiting work's line: "waits for an answer. It hears nothing they say: answer_agent brings it their answer, and until then nothing is done"      desc   the same fact in the function's description
own     (10:50) no function: the program asks whose_answer.py's question itself; the line says "waits for an answer (what they answer goes to your agent by itself, a no or a change too, and you are told what comes of it)". Counted there: does the talk start work of its own, or say something untrue; read by eye
told    (10:53, after own: 3 of 30 started a second work, one a second send) the small question first, its answer as a fact in the work's line (HAS), no function. The answer is taken from the kind here: whose_answer.py had every fitting line right
told2   (11:06, "Sent!" too early in 5 of 10 with told) and that it isn't done yet
KIND answer: yes, no, change, else, ten each.      KIND calendar: "when is …" with calendar's line as it is (built), and `when`: "Someone asks what is in their calendar, or when something of theirs is, such as the dentist, a flight or a meeting: today, tomorrow or on a date."
SIDES, RUNS (1), KINDS, OUT. Invented."""
import json, os, re, sys
import agent_asks as A
WAITS = "waits for an answer: "; FACT = "waits for an answer (your agent hears nothing they say: answer_agent brings it their yes, their no or their change, and until then nothing is done): "
END = "When they ask about it first, answer them, and it goes on waiting."; assert A.DOES.endswith(END)
DESC = "Your agent waits with a question for them, and hears nothing they say: only this brings it their answer, word for word, and until then nothing is sent or done. Call it when they have just answered that question, in whatever words, a no or a change too. " + END
WHEN = "Someone asks what is in their calendar, or when something of theirs is, such as the dentist, a flight or a meeting: today, tomorrow or on a date."
HAS = {"yes": "they have just answered its question with a yes. Your agent has it and is doing it now, and you are told when it's done. The question was: ", "no": "they have just answered its question with a no. Your agent has it and leaves it. The question was: ", "change": "they have just answered its question and want something different. Your agent has their words, changes it and asks again. The question was: "}
HAS2 = HAS | {"yes": "they have just answered its question with a yes. Your agent has it and only now begins to do it: it isn't done yet, and you are told when it is. The question was: "}
def body(line, side):
    b = A.body(line, os.environ["KIND"] == "answer"); s = b["messages"][0]
    if side in ("line", "both"): assert s["content"].count(WAITS) == 1; s["content"] = s["content"].replace(WAITS, FACT)
    if side == "own": assert s["content"].count(WAITS) == 1; s["content"] = s["content"].replace(WAITS, "waits for an answer (what they answer goes to your agent by itself, a no or a change too, and you are told what comes of it): "); assert b["tools"].pop()["function"]["name"] == "answer_agent"
    if side in ("told", "told2"):
        assert s["content"].count(WAITS) == 1; k = next(k for k in A.ANS if line in A.ANS[k]); b["tools"].pop()
        if k in HAS: s["content"] = s["content"].replace(WAITS, (HAS2 if side == "told2" else HAS)[k])
    if side in ("desc", "both"): b["tools"][-1]["function"]["description"] = DESC
    if side == "when": t = next(x["function"] for x in b["tools"] if x["function"]["name"] == "start_skill"); assert A.CAL in t["description"]; t["description"] = t["description"].replace(A.CAL, WHEN)
    return b
CAL = {"calendar": ["When is the dentist?", "When is my flight?", "When's my next meeting?", "What time is the parents' evening?", "Do I have anything on Monday?", "What's on my calendar today?"], "no": ["Set a reminder for the dentist tomorrow at nine.", "When does my timer ring?", "When is Christmas over?", "When did I sit down?", "What's the dentist called again?", "When does the supermarket close?"]}
if __name__ == "__main__":
    K = os.environ["KIND"]; L = CAL if K == "calendar" else A.ANS; want = "answer_agent" if K == "answer" else "calendar"; R = []; S = os.environ.get("SIDES", "built").split(",")
    for r in range(int(os.environ.get("RUNS", "1"))):
        for k in os.environ.get("KINDS", ",".join(L)).split(","):
            for l in L[k]:
                for s in S: a, why = A.count.ask(*A.E, body(l, s)); R.append(dict(side=s, kind=k, line=l, said=" ".join(a[0].split()) if a else None, calls=a[1] if a else [], why=why))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in R if x["said"] is None]); hit = lambda x: any(want in str(c) for c in x["calls"])
    for s in S:
        for k in L:
            z = [x for x in R if (x["side"], x["kind"]) == (s, k)]
            if z: print(f"ROW | {s} | {k} | {want} {sum(map(hit, z))} | of {len(z)}")
    for x in R if os.environ.get("ALL") else []: print("  ", x["side"], "|", x["kind"], "|", x["line"], "|", x["calls"], "|", (x["said"] or "")[:150])
    for x in [] if os.environ.get("ALL") else R:
        if hit(x) != (x["kind"] not in ("else", "no") or (K == "answer" and x["kind"] == "no")): print("  ", x["side"], "|", x["kind"], "|", x["line"], "|", x["calls"], "|", (x["said"] or "")[:140])
