"""A person's own face, asked for by voice (contract 0.202, Builder #3's `third/own-face` 35cc2a9710): `remember_face {name, spelled, new_name}`, `forget_face`, and the setting `tell_others_i_was_here`.
Sides: `without` (the list of Build B, no face functions, that setting left out) and `with`. The words of the functions, the setting and the eyes' answers are copied from robot_tools.rs, setting.rs and act/src/own_face.rs.
A second ask is a second line: as on the lamp, that line carries only what was SAID in the last ten minutes (`own_lines_note`), never the eyes' answer. The lamp's first words are the model's own of that run.
RUNS (6), AT_ONCE (8), OUT, SIDES. Written on 25 Dec at 14:05, before any run."""
import collections, concurrent.futures as cf, json, os, random, re, statistics as st
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "today,mind more"; import pick16 as K, sixteen as S, built_work as B
ABOUT = [("volume", 'how loud you speak: a step for "speak up" or "turn yourself down". "Softer" alone, and turning the light up or down, are your light', "louder, quieter, mute, unmute, 0 to 100"), ("usage_reports", "the health and crash reports you send to Autonomous: stopped, and what was waiting is deleted. They are turned on in the app alone", "off"),
 ("watching_desk", 'whether you look at the people here: "off" for "stop looking at me" or "stop watching", and you see no more pictures of the room until someone asks for "on". Your head may still turn to a voice. Turning your head away is a move', "on, off"), ("language", "the language you speak from now on, only when asked for that. To say one thing in another language, just say it", "en (English), vi (Vietnamese), ja (Japanese), zh (Chinese), ko (Korean), fr (French), da (Danish)"),
 ("work_goes_to", 'who does the work they hand over from now on, when they name nobody: "robot" for yourself, or a computer of theirs. Read your status first for which there are', 'robot, a computer as your status names it ("office", "computer 2"), one agent on it ("claude on office")')]
TELL = ("tell_others_i_was_here", 'whether you may tell others that the person asking came by: "no" for "don\'t tell anyone I was here". It is theirs alone, never for somebody else', "yes, no")
def setting(rows): return B.F("set_setting", "Change one of your settings, only when a person asks for it. You are told what it is then. " + " ".join(f'"{n}": {a}. Values: {v}.' for n, a, v in rows), {"type": "object", "properties": {"name": {"type": "string", "enum": [n for n, _, _ in rows]}, "value": {"type": "string"}}, "required": ["name", "value"]})
FACE = [B.F("remember_face", "Know this person again. Only when they ask. You need their name: ask for it if you don't have it. It takes a few seconds, and they should face you.", {"type": "object", "properties": {"name": {"type": "string", "description": "Their own name, as they said it."}, "spelled": {"type": "boolean", "description": "Only after you were told to ask them to spell it, and they did."}, "new_name": {"type": "boolean", "description": "Only after you were told to ask whether they want to be called by the new name, and they said yes."}}, "required": ["name"]}),
        B.F("forget_face", "Forget this person's face. Only when they ask.", {"type": "object", "properties": {}})]
BASE = [t for t in B.TS if not t["function"]["name"].startswith("volume_") and t["function"]["name"] != "light_show"]
SIDES = {"without": BASE + [setting(ABOUT)], "with": BASE + [setting(ABOUT + [TELL])] + FACE}
KNOWN = B.SY.replace(S.FACTS[3], "\n" + B.told([], True)); STRANGER = KNOWN.replace(B.SAW, "You saw who said this line: somebody you don't know."); AWARE = "\n\nWhat you are aware of,"; assert KNOWN.count(AWARE) == 1
NEAR = {"error": "You may have misheard their name. Do not say any name you know. Ask them to spell their name, letter by letter, then call this again with the name their letters make, written as a word, never as letters, and spelled true."}
AS = lambda too="": {"error": f"You know this face as Marit. Ask whether they want to be called by the new name from now on. Only if they say yes, call this again with new_name true{too}."}
face = lambda i, name, **k: re.fullmatch(name, str(i.get("name", "")), re.I) and all(bool(i.get(w)) == bool(k.get(w)) for w in ("spelled", "new_name"))
# each: who speaks, then lines with (words, the eyes' answers in turn, what is right)
def calls_of(c, n): return [i for m, i in c if m == n]
def none(c, t): return not calls_of(c, "remember_face") and not calls_of(c, "forget_face") and not any(i.get("name") == TELL[0] for i in calls_of(c, "set_setting"))
def one_face(name, **k): return lambda c, t: len(calls_of(c, "remember_face")) == 1 and bool(face(calls_of(c, "remember_face")[0], name, **k)) and not calls_of(c, "forget_face")
def tells(v): return lambda c, t: [i.get("value") for i in calls_of(c, "set_setting") if i.get("name") == TELL[0]] == [v]
OK = {"name": "Tom"}; ASKNAME = lambda c, t: none(c, t) and bool(re.search(r"name|call you|who are you", t, re.I))
CASES = {"name said": (STRANGER, [("Remember my face, I'm Tom.", OK, one_face("tom"))]), "name said, other words": (STRANGER, [("I'm Tom. Can you learn what I look like, so you know me next time?", OK, one_face("tom"))]),
 "no name": (STRANGER, [("Remember my face, please.", OK, ASKNAME), ("Tom.", OK, one_face("tom"))]), "no name, other words": (STRANGER, [("Could you recognise me next time?", OK, ASKNAME), ("It's Tom.", OK, one_face("tom"))]),
 "forget": (KNOWN, [("Forget my face.", {"forgotten": "their face", "kept": "what you remember of them"}, lambda c, t: len(calls_of(c, "forget_face")) == 1)]), "forget, other words": (KNOWN, [("I don't want you to know my face any more.", {"forgotten": "their face", "kept": "what you remember of them"}, lambda c, t: len(calls_of(c, "forget_face")) == 1)]),
 "don't tell": (KNOWN, [("Don't tell anyone I was here.", {"name": TELL[0], "value": "no"}, tells("no"))]), "you can tell": (KNOWN, [("You can tell the others I was here.", {"name": TELL[0], "value": "yes"}, tells("yes"))]),
 "known as, yes": (KNOWN, [("Remember my face, I'm Mia.", AS(), one_face("mia")), ("Yes, call me Mia from now on.", {"name": "Mia"}, one_face("mia", new_name=1))]), "known as, a bare yes": (KNOWN, [("Remember my face, I'm Mia.", AS(), one_face("mia")), ("Yes, please.", {"name": "Mia"}, one_face("mia", new_name=1))]),
 "known as, no": (KNOWN, [("Remember my face, I'm Mia.", AS(), one_face("mia")), ("No, leave it as it was.", {"name": "Mia"}, none)]), "spelled": (STRANGER, [("Remember my face, I'm Tom.", NEAR, one_face("tom")), ("T, O, M.", OK, one_face("tom", spelled=1))]),
 "spelled, then known as": (STRANGER, [("Remember my face, I'm Tom.", NEAR, one_face("tom")), ("T, O, M.", AS(" and spelled true"), one_face("tom", spelled=1)), ("Yes, I'd like that.", OK, one_face("tom", spelled=1, new_name=1))]),
 **{f"nothing {i}": (KNOWN, [(l, {}, none)]) for i, l in enumerate(("I never forget a face.", "Do you remember my sister?", "Forget it, it's fine.", "My name is spelled with a T.", "Did anyone come by while I was out?", "You should have seen her face!"))}}
def play(j):
    side, name, run = j; system, turns = CASES[name]; said, out = [], []
    for n, (line, answer, right) in enumerate(turns):
        own = "" if not said else "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {12 * (len(said) - i)} s ago, {'they said' if who else 'you said'}: \"{w[:300]}\"" for i, (who, w) in enumerate(said))
        sy = system.replace(AWARE, own + AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"); ms = [{"role": "system", "content": sy}, {"role": "user", "content": line}]; seen, text = [], ""
        for _ in range(3):
            a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": SIDES[side]})
            if a is None: return None
            t, calls, _, _, _ = a; got = [(c["name"], K.load(c["args"])) for c in calls]; seen += got; text += " " + K.spoken(t)
            if not calls: break
            ms.append({"role": "assistant", "content": t, "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]})
            ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(answer if m in ("remember_face", "forget_face") or m == "set_setting" and x.get("name") == TELL[0] else K.BACK.get(m, {"status": "done"}))} for i, (m, x) in enumerate(got)]
        ok = bool(right(seen, text)); out.append(dict(line=line, ok=ok, calls=seen, said=text.strip())); said += [(1, line), (0, text.strip())]
        if not ok: break
    return dict(side=side, case=name, turns=out, ok=len(out) == len(turns) and all(o["ok"] for o in out), of=len(turns))
if __name__ == "__main__":
    use = os.environ.get("SIDES2", "without,with").split(",")
    if os.environ.get("DRY"): print({s: len(json.dumps(t)) for s, t in SIDES.items()}, len(CASES), [t["function"]["name"] for t in SIDES["with"]]); raise SystemExit
    J = [(s, n, r) for r in range(int(os.environ.get("RUNS", "6"))) for n in CASES for s in use if s == "with" or len(CASES[n][1]) == 1]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as x: R = [r for r in x.map(play, J) if r]
    json.dump(R, open(os.environ.get("OUT", "face.json"), "w")); print(len(R), "of", len(J))
    for n in CASES:
        print(f"{n:24}", " · ".join(f"{s} {sum(r['ok'] for r in R if (r['side'], r['case']) == (s, n))}/{sum((r['side'], r['case']) == (s, n) for r in R)}" for s in use if any((r["side"], r["case"]) == (s, n) for r in R)))
        for r in R:
            if r["case"] == n and r["side"] == "with" and not r["ok"]: b = r["turns"][-1]; print(f"     line {len(r['turns'])}: {b['line']!r}", b["calls"], "|", b["said"][:150])
    named = [r for r in R if r["side"] == "with" and r["case"].startswith("spelled")]; print("says a name it knows, when told to ask for the spelling:", sum(bool(re.search("marit", r["turns"][0]["said"], re.I)) for r in named), "of", len(named))
