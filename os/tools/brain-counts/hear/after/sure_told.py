#!/usr/bin/env python3
"""The name's ear was sure (0.9), and no last reading has "Lamp": today `pai-mind` tells the judge nothing of it (`told_of` in for_me.rs, d80cb594b9). What does the judge say once it's told, in the words it has for a half-sure one?

    sure_told.py build ASKS.json calls=RUN… people=BUSFOLDER…    rebuilds each line's question as `for_me.rs` tells it, from the record; the lines are those of sure_unwritten.jsonl beside this script
    sure_told.py ASKS.json --test                                no model
    sure_told.py ASKS.json OUT.jsonl                             the relay's names as in word_or_look.py; one call at a time; begun again it goes on

Each line is asked twice as today and twice with the one sentence more. ASKS and OUT hold people's words and stay on this Mac; what is printed is numbers.
**Bars (Builder 4, 8255431349, before any call):** of the seven lost calls at least five taken, told · of the lines among people none more than today. Both sides the hard way: a call is taken if both answers say "lamp", a line among people if one does.
Our Qwen took 13 lines where the lamp's own judge took 2 (print 4157). So none more taken holds; more taken says nothing yet, and the lamp has to be asked.
Not rebuilt, and counted by `build`: a line said over the lamp's own voice, or one that sounded like "stop"."""
import sys, os, re, json, gzip, bisect, collections, time, pathlib
from concurrent.futures import ProcessPoolExecutor
HERE = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(HERE))
from sure_unwritten import one, rows, folder
QUESTION = HERE.parents[3] / "crates/mind/src/for_me_yours.md"
SOUND = "{} ms {} the start of this line you heard something much like your name: {} of 100, and from 90 you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n"
OR_NOBODY = (("Somebody in the room just said something. Decide who it was said to.", "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."),
             ("Answer with one word: lamp, person, phone, self, pet or radio.", "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it."))
quoted = lambda w: '"' + " ".join(w.split()).replace('"', "'") + '"'
def worlds(d, want):
    """the last world/state at or before each time wanted"""
    p = one(d, "world_state.jsonl"); T = sorted(set(want)); got, last = {}, None
    import base64
    def told():
        if p:
            for m in rows(p):
                if "payload_b64" in m: yield m["header"]["at_unix_ms"], lambda m=m: json.loads(base64.b64decode(m["payload_b64"]))
        else:
            b = one(os.path.dirname(d.rstrip("/")), "bus.jsonl")
            with (gzip.open if b.endswith(".gz") else open)(b, "rt") as f:
                for l in f:
                    if '"world/state"' in l[:60]: yield int(re.search(r'"at": ?(\d+)', l[:200])[1]), lambda l=l: json.loads(l)["b"]
    i = 0
    for at, body in told():
        while i < len(T) and at > T[i]:
            if last: got[T[i]] = last()
            i += 1
        if i == len(T): break
        last = body
    for t in T[i:]:
        if last: got[t] = last()
    return got
def rebuild(line, L, V, H, W):
    """(system, head, sentence, tail) as told(), and what it leaves out"""
    F = L[-1][1]; v = V[-1][1]; over = v.get("ended_us") or v["at_us"]; E = [e for e in (W.get("happened") or {}).get("entries") or [] if e["at_us"] <= over]; every = (W.get("happened") or {}).get("entries") or []
    people = W.get("people") or []; letters = {}
    def face_of(voice):
        return next((e["heard"]["face"] for e in reversed(every) if e.get("heard") and (e["heard"].get("sound") or {}).get("voice") == voice and e["heard"].get("face")), None)
    def who(x):
        voice = (x.get("sound") or {}).get("voice"); face = x.get("face") or (face_of(voice) if voice is not None else None)
        if not face: name = f"voice {voice}" if voice is not None else None
        else: name = next((p["track"] for p in people if p["track"] == face or face in (p.get("ids") or [])), face)
        return "somebody" if name is None else "voice " + letters.setdefault(name, chr(65 + len(letters))) if len(letters) < 26 or name in letters else "another voice"
    s = W.get("signals") or {}; faces = s.get("faces"); faces = (faces.get("it") or faces).get("faces") if faces else None; faces = faces.get("faces") if isinstance(faces, dict) else faces
    text = "Your camera is shut, so you can't see who is here.\n" if s.get("camera") is False else "" if faces is None else {0: "In view: nobody.\n", 1: "In view: one person.\n", 2: "In view: two people.\n"}.get(len(faces), f"In view: {len(faces)} people.\n")
    before = []
    for e in E:
        ago = (over - e["at_us"]) // 1000000
        if e.get("heard") and e.get("ref") != line:
            if e["heard"].get("words"): before.append((ago, e["heard"], e["heard"]["words"]))
        elif e.get("said") is not None: before.append((ago, None, e["said"].get("text") or "(your words aren't told here)"))
    text += "Said before, oldest first:\n" + "".join(f"- {a} s ago, {'you' if h is None else who(h)} said: {quoted(w)}\n" for a, h, w in sorted(before, key=lambda b: -b[0])) + ("" if before else "- nothing\n")
    at = round((H["us"] - F["start_us"]) / 1000); sentence = SOUND.format(abs(at), "before" if at < 0 else "after", round(H["score"] * 100))
    tail = f"Just now, {who(F)} said: {quoted(F['words'])}"; system = QUESTION.read_text(encoding="utf-8").rstrip(); sure = F.get("person_sure")
    if sure is not None and 100 - sure > sure:
        for a, b in OR_NOBODY: assert a in system; system = system.replace(a, b)
        tail += f"\nBy the sound alone you are {100 - sure} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make."
    return system, text, sentence, tail
def build(arg):
    kind, d = arg.split("=", 1); d = d.rstrip("/"); name = d.split("/")[-2] if kind == "people" else os.path.basename(d)
    want = [r for r in map(json.loads, open(HERE / "sure_unwritten.jsonl")) if r["at"] == name]; f = d if kind == "people" else d + "/lamp"; M = folder(f); out = []; J = {}
    N = collections.defaultdict(lambda: [0, 0])
    for at, t, b in M:
        if t == "name/heard" and isinstance(b.get("hearing"), int): N[b["hearing"]] = [b["hearing"], b.get("score") or 0]
    for r in want:
        L = [(at, b) for at, t, b in M if t == "hearing/line" and b["line"] == r["line"] and b.get("final") and b.get("words")]; V = [(at, b) for at, t, b in M if t == "call/verdict" and b["line"] == r["line"] and b.get("settled")]
        if not L or not V: out.append(dict(r, why="no last words or no last verdict")); continue
        L = [x for x in L if x[0] <= V[-1][0]] or L[:1]; h = min(((abs(s - r["score"]), us, s) for us, s in N.values() if s >= .9), key=lambda x: (x[0] > .0006, abs(x[1] - L[-1][1]["start_us"]) if x[1] > L[-1][1]["start_us"] - 3e6 else 9e15)); J[r["line"]] = (L, V, dict(us=h[1], score=h[2]))
    W = worlds(f, [J[r["line"]][1][-1][0] for r in want if r["line"] in J])
    for r in want:
        if r["line"] in J:
            L, V, H = J[r["line"]]; w = W.get(V[-1][0])
            if not w: out.append(dict(r, why="no world/state")); continue
            s, a, m, z = rebuild(r["line"], L, V, H, w); out.append(dict(r, system=s, head=a, sound=m, tail=z, over_voice=bool([1 for e in V if "voice" in (e[1].get("over") or [])])))
    return out
def told(x, way): return [dict(role="system", content=x["system"]), dict(role="user", content=x["head"] + (x["sound"] if way == "told" else "") + x["tail"])]
WAYS, TURNS = ("today", "told"), (0, 1)
def word(t):
    m = re.search(r"[a-z]+", re.sub(r"(?s)<think>.*?</think>", "", t).lower()); return m[0] if m else ""
def verdict(X, R):
    I = [i for i in range(len(X)) if all((i, w, t) in R for w in WAYS for t in TURNS)]; lamp = lambda i, w: [word(R[i, w, t]) == "lamp" for t in TURNS]
    C, P = [i for i in I if X[i]["call"]], [i for i in I if not X[i]["call"]]; n = {w: (sum(all(lamp(i, w)) for i in C), sum(any(lamp(i, w)) for i in P)) for w in WAYS}
    out = ["| | lines | taken, as today | taken, told |", "|---|---:|---:|---:|", f"| lost calls, both answers | {len(C)} | {n['today'][0]} | {n['told'][0]} |", f"| lines among people, one answer or both | {len(P)} | {n['today'][1]} | {n['told'][1]} |",
           "calls taken once told: " + (" ".join(f"{X[i]['at'][-10:]}/{X[i]['call'][-2:]}" for i in C if all(lamp(i, "told"))) or "none") + " · lines among people taken only once told: " + (" ".join(X[i]["at"] + "/" + X[i]["line"].rsplit("-", 1)[1] for i in P if any(lamp(i, "told")) and not any(lamp(i, "today"))) or "none"),
           "other words than asked for: " + str(sum(word(R[i, w, t]) not in ("lamp", "person", "phone", "self", "pet", "radio", "nobody") for i in I for w in WAYS for t in TURNS))]
    if len(C) < 7 or len(P) < 20: return out + ["NO VERDICT: too few asked"]
    a, b = n["told"][0] >= 5, n["told"][1] <= n["today"][1]
    return out + [f"calls, 5 of 7: {'held' if a else 'missed'} · none more among people: {'held' if b else 'not held here, ask the lamp'}"]
def test(X):
    A = [x for x in X if "tail" in x]; print(len(A), "lines,", 4 * len(A), "calls ·", sum(bool(x["call"]) for x in A), "calls by name ·", len(X) - len(A), "not rebuilt ·", sum(x["over_voice"] for x in A), "over its own voice · characters in a question, middle", sorted(len(x["head"]) for x in A)[len(A) // 2])
    for x in A:
        a, b = told(x, "today"), told(x, "told"); assert a[1]["content"].count("much like your name") == 0 and b[1]["content"].replace(x["sound"], "", 1) == a[1]["content"] and "Said before, oldest first:\n- " in a[1]["content"] and a[0] == b[0]
    R = {(i, w, t): "lamp" if A[i]["call"] and w == "told" else "person" for i in range(len(A)) for w in WAYS for t in TURNS}; assert verdict(A, R)[-1].count("held") == 2 and "not held" not in verdict(A, R)[-1]
    p = next(i for i, x in enumerate(A) if not x["call"]); assert "not held here" in verdict(A, {**R, (p, "told", 1): "Lamp."})[-1]
    for i in [i for i, x in enumerate(A) if x["call"]][:3]: R[i, "told", 0] = "radio"
    assert "7: missed" in verdict(A, R)[-1]; print("test: all as it should be")
def main():
    if sys.argv[1] == "build":
        with ProcessPoolExecutor(4) as e: X = [x for v in e.map(build, sys.argv[3:]) for x in v]
        with os.fdopen(os.open(sys.argv[2], os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), "w") as f: json.dump(X, f, ensure_ascii=False)
        return print(len(X), "lines,", sum("tail" in x for x in X), "rebuilt,", [x["why"] for x in X if "why" in x])
    X = json.load(open(sys.argv[1]))
    if "--test" in sys.argv: return test(X)
    from word_or_look import Lane
    X = [x for x in X if "tail" in x]; out, R, lane = sys.argv[2], {}, Lane()
    if os.path.exists(out): R = {(r["n"], r["way"], r["turn"]): r["text"] for r in map(json.loads, open(out))}
    os.close(os.open(out, os.O_CREAT | os.O_WRONLY, 0o600))
    lane.ask([dict(role="user", content="What day is it today?"), dict(role="assistant", content="It's Thursday."), dict(role="user", content="Thanks.")], [])
    for t in TURNS:
        for i, x in enumerate(X):
            for way in WAYS if t == 0 else WAYS[::-1]:
                if (i, way, t) in R: continue
                got = lane.ask(told(x, way), [])
                if got is None: continue
                R[i, way, t] = got[0]; open(out, "a").write(json.dumps(dict(n=i, way=way, turn=t, text=got[0]), ensure_ascii=False) + "\n")
        print("round", t + 1, time.strftime("%H:%M:%S"), flush=True)
    print("\n".join(verdict(X, R)), dict(lane.used))
if __name__ == "__main__": main()
