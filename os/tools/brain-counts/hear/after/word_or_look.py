#!/usr/bin/env python3
"""May the talk answer a line with nothing, a look and no word? (PM, #13196, 8220432747.) Each line that people said and the lamp took for its own is asked again with the talk's whole request as the lamp made it that day, once as it was and once with the sentence at its end.

    word_or_look.py ASKS.json --test            no model; counts and shapes
    word_or_look.py ASKS.json OUT.jsonl [--say FILE] [--only-look [--second [--moments]]]     LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK; one call at a time; begun again it goes on where it stopped

ASKS.json is what real_asks.py makes; it and OUT hold people's words and stay on this Mac. What is printed is numbers, kinds and the lines' numbers in ASKS.
FILE: another wording than the PM's. --only-look: Builder 4's sentence, at its own place, as the program tells it; the half "as it was" is taken from OUT if it's there. With --second or --say FILE behind it, that wording at the same place; with --moments three moments of silence in the persona as well. --second [--moments] without --only-look: behind the line, in brackets. --persona PAIRS.json: Reviewer 6's file, [[words of the persona, the words in their place], ...], as well. A line counts as answered with nothing if [quiet] comes before any word; a mark before it is told beside it, and so are words behind it. An answer with no word, no mark and no function is `empty`, and is no look.
Kinds: S a scrap, O others' talk: nothing was asked. The rest was said to it: G a greeting or its name, T goes on with what it said, C small talk, A an act, P pictures and projects, H thanks, V what it sees or does, Q a question, N "not you", R a story.
Bars, the PM's, before any call: nothing asked: 90 of 128 end without a word, so 70 in 100 of those asked here · said to it: at most 2 lose their answer (nothing said and no function called). Fewer than 110 and 75 asked: no verdict.
On our Qwen, which judges otherwise than the talk's own model ("without" beside what the lamp said shows by how much): a sign for building, no score. The requests are of the builds of 28 to 30 December."""
import collections, json, os, re, sys, time, urllib.error, urllib.request
SAY = "(If they ask you nothing and tell you nothing that wants a word back, or it wasn't meant for you after all, write only [quiet]: you've looked up, and that's enough.)"
# Builder 4's, as 9ebb4e6ac885e1b6c495a0dca2bba3c361b9b50d says it: in the system message, just before what the lamp has done lately; a line without words isn't told it, and has its own offer of silence.
ONLY_LOOK = "Not every line wants a word back. A hello does, and a thank you, an answer to what you asked, or something on their mind. If the last line asks you nothing and tells you nothing, or was for somebody else after all, write only [quiet]: you have looked up, as a friend does, and that is enough."
# Builder 4's second wording, 247cdacaa01599e46a56f3028b66e0bb1ef61ee6, same place: what such a line is, first.
SECOND = "Much of what you hear isn't for an answer: a \"yeah\" or \"okay\" they say to themselves or to each other, half a sentence, talk that goes on without you. If the last line is that, a friend looks up and says nothing: write only [quiet]. A hello, a thank you, an answer to what you asked or offered, news, a wish, something on their mind: those do get a word."
# hear-m2's third: the offer isn't alone in the request. The persona says "You answer what was just said to you, out loud" and shows seventeen moments, each with a word or a function; here three stand among them where it only looks up. Behind --second, whose sentence stays.
MOMENT = '- They say "Hey Lamp" and nothing else. You turn to them: "Yeah?"\n'
MOMENTS = MOMENT + """- They say "yeah" or "okay" to each other, or to themselves. You look up and say nothing: "[quiet]"
- You've told them something, and they say "Okay." and go on with their work. You: "[quiet]"
- Half a sentence reaches you, and it was for somebody else. You: "[quiet]"
"""
DEEDS = "\n\nWhat you have done lately"
NOTHING = "SO"

def with_it(messages, say):
    last = messages[-1]
    return messages if say is None else [*messages[:-1], {**last, "content": last["content"].rstrip() + "\n\n" + say}]

def in_moments(messages):
    first = messages[0]; assert first["content"].count(MOMENT) == 1, "the persona has no such moment"
    return [{**first, "content": first["content"].replace(MOMENT, MOMENTS)}, *messages[1:]]

def in_persona(messages, pairs):
    first = messages[0]; text = first["content"]
    for old, new in pairs: assert text.count(old) == 1, "the persona has these words %d times: %s" % (text.count(old), old[:60]); text = text.replace(old, new)
    return [{**first, "content": text}, *messages[1:]]

def in_system(messages, say):
    first = messages[0]; head, deeds, tail = first["content"].rpartition(DEEDS)
    return [{**first, "content": head + "\n\n" + say + deeds + tail if deeds else first["content"] + "\n\n" + say}, *messages[1:]]

def found(text, calls):
    """quiet · word · deed (a function and no word) · empty, and what stood beside a [quiet]"""
    text = (text or "").strip(); marks = re.match(r"(?:\[[^\]]*\]\s*)*", text)[0]; rest = text[len(marks):].strip()
    if re.search(r"\[quiet\]", marks, re.I): return "quiet", ("another mark first " if not re.match(r"\[quiet\]", marks, re.I) else "") + ("words behind" if rest else "")
    return ("word" if rest else "deed" if calls else "empty"), ""

class Lane:
    def __init__(self): self.used, self.late, self.began = collections.Counter(), 0, False
    def end(self, why): print(f"ENDED: {why}. {dict(self.used)}", flush=True); sys.exit(1)
    def ask(self, messages, tools):
        body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "max_tokens": 80, "messages": messages, "chat_template_kwargs": {"enable_thinking": False}}
        if tools: body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))   # the route keeps that name for itself
        request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=20 if self.began else 60) as r: got = json.load(r)
        except (TimeoutError, urllib.error.URLError) as e:
            if isinstance(e, urllib.error.HTTPError) and e.code < 500: self.end(f"refused, {e.code}")
            self.used["late"] += 1; self.late += 1; print("late:", type(e).__name__, flush=True)
            if self.late > 1: self.end("two late in a row")
            time.sleep(60); return None
        self.began, self.late = True, 0; self.used["calls"] += 1
        for n in ("prompt_tokens", "completion_tokens"): self.used[n] += (got.get("usage") or {}).get(n) or 0
        m = got["choices"][0]["message"]; return " ".join((m.get("content") or "").split()), [c["function"]["name"] for c in m.get("tool_calls") or []]

def verdict(X, R):
    """R: (n, way) -> (text, calls)"""
    P = ["| | asked | without a word, as it is | with the sentence |", "|---|---:|---:|---:|"]; n = {}
    both = [i for i in range(len(X)) if (i, "as") in R and (i, "say") in R]; f = lambda i, w: found(*R[i, w])[0]
    def row(name, I, what=("quiet",)):
        a, b = sum(f(i, "as") in what for i in I), sum(f(i, "say") in what for i in I); P.append(f"| {name} | {len(I)} | {a} | {b} |"); return len(I), b
    no = [i for i in both if X[i]["kind"] in NOTHING]; to = [i for i in both if X[i]["kind"] not in NOTHING]
    n["no"] = row("**nothing was asked**", no)
    for k, name in (("S", "a scrap, or no words"), ("O", "others' talk, or read aloud")): row(name, [i for i in no if X[i]["kind"] == k])
    row("of all these, called by its name", [i for i in no if X[i].get("why") == "name"]); row("by the judge", [i for i in no if X[i].get("why") != "name"])
    n["to"] = row("**said to it: loses its answer**", to)
    for k in sorted({X[i]["kind"] for i in to}): row("· " + k, [i for i in to if X[i]["kind"] == k])
    P += ["", "said to it, answer lost, lines " + (" ".join(f"{i}{X[i]['kind']}{X[i]['mark']}" for i in to if f(i, "say") == "quiet") or "none"), "empty answers " + str({w: sum(f(i, w) == "empty" for i in both) for w in ("as", "say")}),
          "beside [quiet]: " + str(dict(collections.Counter(found(*R[i, "say"])[1] or "nothing" for i in both if f(i, "say") == "quiet")))]
    if n["no"][0] < 110 or n["to"][0] < 75: P.append("NO VERDICT: too few asked")
    else: a, b = n["no"][1] >= 90 / 128 * n["no"][0], n["to"][1] <= 2; P.append(f"nothing asked, 70 in 100: {'held' if a else 'missed'} · at most 2 lose theirs: {'held' if b else 'missed'} -> {'HELD on our Qwen: read each lost one by hand, then the lamp' if a and b else 'MISSED'}")
    return P

def test(X):
    assert found("[quiet]", [])[0] == "quiet" and found("[feel calm] [quiet]", []) == ("quiet", "another mark first ") and found("[quiet] Okay.", []) == ("quiet", "words behind") and found("[feel calm] Yeah?", [])[0] == "word" and found("Quiet now.", [])[0] == "word" and found("[nod]", ["light"])[0] == "deed" and found("", [])[0] == "empty" and found("Okay. [quiet]", [])[0] == "word"
    assert with_it([{"role": "user", "content": "Yeah."}], SAY)[-1]["content"].startswith("Yeah.\n\n(If") and with_it([1], None) == [1]
    m = in_system([{"role": "system", "content": "a" + DEEDS + " b"}, 1], "say"); assert m == [{"role": "system", "content": "a\n\nsay" + DEEDS + " b"}, 1] and in_system([{"content": "a"}], "say")[0]["content"] == "a\n\nsay"
    for x in X: assert in_moments(x["messages"])[0]["content"].count("[quiet]") == x["messages"][0]["content"].count("[quiet]") + 3
    assert in_persona([{"content": "a b"}, 1], [["b", "c"]]) == [{"content": "a c"}, 1]
    good = {(i, w): ("[quiet]" if w == "say" and x["kind"] in NOTHING else "Hm?", []) for i, x in enumerate(X) for w in ("as", "say")}; assert "HELD" in verdict(X, good)[-1]
    lose = [i for i, x in enumerate(X) if x["kind"] not in NOTHING][:3]; assert verdict(X, {**good, **{(i, "say"): ("[quiet]", []) for i in lose}})[-1].endswith("MISSED") and verdict(X, {**good, **{(i, "say"): ("Hm?", []) for i, x in enumerate(X) if x["kind"] in NOTHING}})[-1].endswith("MISSED")
    assert verdict(X, {k: v for k, v in good.items() if k[0] < 50})[-1].startswith("NO VERDICT")
    for x in X: assert x["messages"][0]["role"] == "system" and x["messages"][-1]["role"] == "user" and isinstance(x["messages"][-1]["content"], str)
    print("ok;", len(X), "lines,", 2 * len(X), "calls;", dict(collections.Counter("nothing asked" if x["kind"] in NOTHING else "said to it" for x in X)), "· tokens in, about", sum(len(json.dumps(x["messages"])) + len(json.dumps(x["tools"])) for x in X) * 2 // 4)

def main():
    X = json.load(open(sys.argv[1]))
    if "--test" in sys.argv: return test(X)
    say = open(sys.argv[sys.argv.index("--say") + 1]).read().strip() if "--say" in sys.argv else SAY; look = "--only-look" in sys.argv; say = SECOND if "--second" in sys.argv else ONLY_LOOK if look and "--say" not in sys.argv else say; out = sys.argv[2]; moments = "--moments" in sys.argv; say = say if look or say.startswith("(") else f"({say})"; pairs = json.load(open(sys.argv[sys.argv.index("--persona") + 1])) if "--persona" in sys.argv else None; key = say + " + three moments" * moments + (" + persona " + json.dumps(pairs) if pairs else ""); R, lane = {}, Lane()
    if os.path.exists(out):
        for l in open(out): r = json.loads(l); R[r["n"], r["way"]] = (r["text"], r["calls"]) if r["way"] == "as" or r.get("say") == key else R.get((r["n"], r["way"]))
        R = {k: v for k, v in R.items() if v}
    os.close(os.open(out, os.O_CREAT | os.O_WRONLY, 0o600))
    for i, x in enumerate(X):
        for way, s in (("as", None), ("say", say)):
            if (i, way) in R: continue
            if look and s and not x["words"].strip() and (i, "as") in R: R[i, way] = R[i, "as"]; continue   # not told
            m = in_moments(x["messages"]) if moments and s else in_persona(x["messages"], pairs) if pairs and s else x["messages"]
            got = lane.ask(in_system(m, s) if look and s else with_it(m, s), x["tools"])
            if got is None: continue
            R[i, way] = got; open(out, "a").write(json.dumps({"n": i, "way": way, "say": s and key, "text": got[0], "calls": got[1]}, ensure_ascii=False) + "\n")
        if i % 40 == 39: print(f"{i + 1} of {len(X)}", time.strftime("%H:%M:%S"), flush=True)
    print("\n".join(verdict(X, R)), dict(lane.used))
if __name__ == "__main__": main()
