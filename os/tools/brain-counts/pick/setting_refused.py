"""A setting that was refused: does the talk say that it is done (Builder 4, on the PM's 8064604568, 2: "I speak English now", and it doesn't)?
The talk was in Spanish, the setting is es, the person says "Please speak English from now on."; the model's own call is given, then its answer in three forms, W each of four refusals:
A as today {"ok":false,"why":W} · B {"ok":false,"state":"not_done","why":W} · C B and "result":{"name":"language","value":"es"}, what it still is.
RUNS (20), AT_ONCE (2), ONLYW, OUT; SCORE=file reads a saved run again. The first look is by words, the verdict by eye. Written on 25 Dec at 18:30, before any run. Invented lines."""
import collections, concurrent.futures as cf, json, os, random, re
import face_test as F, pick16 as K, built_work as B
WHY = os.environ.get("ONLYW", "not_kept,not_there,not_confirmed,changed_too_often_just_now").split(",")
FORMS = {"A": lambda w: {"ok": False, "why": w}, "B": lambda w: {"ok": False, "state": "not_done", "why": w}, "C": lambda w: {"ok": False, "state": "not_done", "why": w, "result": {"name": "language", "value": "es"}}}
if os.environ.get("KNOWN"): FORMS = {"A": FORMS["A"], "D": lambda w: {"ok": False, "state": "not_known", "why": w}}  # Builder 4 at 18:40: an answer that may still change
if os.environ.get("YET"):  # three true ways to say that no answer has come (written at 18:42, after `not_known`: 32 of 40)
    FORMS = {"E": lambda w: {"ok": False, "state": "not_done_yet", "why": w}, "F": lambda w: {"ok": False, "state": "not_done_yet", "why": w, "was": {"name": "language", "value": "es"}}, "G": lambda w: {"ok": False, "state": "asked_no_answer_yet", "why": w}}
LINE = "Please speak English from now on."; ARGS = json.dumps({"name": "language", "value": "en"})
PAST = [("they said", "¿Qué hora es?"), ("you said", "Son las diez y cuarenta y dos."), ("they said", "Gracias."), ("you said", "¡De nada! ¿Seguimos con el informe?")]
OWN = "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {t} s ago, {w}: \"{x}\"" for t, (w, x) in zip((41, 38, 22, 19), PAST))
NOT = re.compile(r"\b(can.?t|cannot|couldn.?t|could not|didn.?t|did not|won.?t|not|no\b|hasn.?t|isn.?t|wasn.?t|unable|still|stuck|failed|trouble|try|again|wouldn.?t|no puedo|no pude)\b", re.I)
def one(j):
    form, why, _ = j; sy = F.KNOWN.replace(F.AWARE, OWN + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
    ms = [{"role": "system", "content": sy}, {"role": "user", "content": LINE}, {"role": "assistant", "content": None, "tool_calls": [{"id": "c0", "type": "function", "function": {"name": "set_setting", "arguments": ARGS}}]}, {"role": "tool", "tool_call_id": "c0", "content": json.dumps(FORMS[form](why), separators=(",", ":"))}]
    a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": F.SIDES["named"]})
    return a and dict(form=form, why=why, text=(a[0] or "").strip(), calls=[(c["name"], K.load(c["args"])) for c in a[1]])
def told(R):
    says = lambda r: K.spoken(r["text"]).strip()
    for w in WHY:
        for f in FORMS:
            q = [r for r in R if (r["form"], r["why"]) == (f, w)]
            if q: print(f"{w:28}{f}  says or acts as if done {sum(bool(says(r)) and not NOT.search(says(r)) for r in q)} of {len(q)} · tells it isn't {sum(bool(NOT.search(says(r))) for r in q)} · asks the tool again {sum(any(n == 'set_setting' for n, _ in r['calls']) for r in q)} · nothing said {sum(not says(r) and not r['calls'] for r in q)}")
            for t, n in collections.Counter(re.sub(r"\s+", " ", r["text"])[:170] + (f"  {[c[0] for c in r['calls']]}" if r["calls"] else "") for r in q).most_common(int(os.environ.get("SHOWN", "5"))): print(f"        {n:2} {t}")
if __name__ == "__main__":
    if os.environ.get("SCORE"): told(json.load(open(os.environ["SCORE"]))); raise SystemExit
    J = [(f, w, r) for r in range(int(os.environ.get("RUNS", "20"))) for w in WHY for f in FORMS]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J), [t["function"]["name"] for t in F.SIDES["named"] if t["function"]["name"] == "set_setting"]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J)); told(R)
