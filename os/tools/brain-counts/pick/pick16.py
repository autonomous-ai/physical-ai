"""Does each mind pick the right way, a fact it has, a tool or a skill, and how soon does the talk speak and act? (the PM's numbers 1 and 2, #12831)
MIND=talk (the talker's route) or think (the stream's). Two lists on the same moment and requests: `sixteen` (sixteen.py) and `today` (today's functions; in the thinking, today's kinds of action).
Counted by which call is made and what it holds; for a fact: no call to look it up, and the fact in the words. DRY=1 asks nobody. RUNS (3), AT_ONCE (8 talk, 10 think), SIDES, OUT; PERSON: a picture of somebody at a desk, for the thinking."""
import base64, collections, concurrent.futures as cf, json, os, re, statistics as st, time, urllib.request
import asks as A, sixteen as S
MIND = os.environ.get("MIND", "talk"); RUNS = int(os.environ.get("RUNS", "3")); DRY = os.environ.get("DRY"); T = S.T
ASKS = {"thirty": A.TALK if MIND == "talk" else A.THINK, "fresh": A.FRESH, "memo": A.MEMO, "tea": A.TEA, "claim": A.CLAIM}[os.environ.get("SET", "thirty")]
GESTURE = {"move", "light", "body", "note", "talk", "intention"}  # may go with any answer
def spoken(t): return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*(\]|$)|<[^>]*(>|$)", "", t)).strip()
def stream(body):
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        text, calls, word, act, t0 = "", {}, None, None, time.monotonic()
        try:
            for l in urllib.request.urlopen(q, timeout=40):
                l = l.decode().strip()
                if not l.startswith("data:") or l == "data: [DONE]": continue
                for c in json.loads(l[5:]).get("choices") or []:
                    d = c.get("delta") or {}; text += d.get("content") or ""
                    if word is None and spoken(text): word = time.monotonic() - t0
                    for x in d.get("tool_calls") or []:
                        k = calls.setdefault(x.get("index", 0), {"id": "", "name": "", "args": ""}); k["id"] = x.get("id") or k["id"]; f = x.get("function") or {}; k["name"] += f.get("name") or ""; k["args"] += f.get("arguments") or ""
                        if act is None:
                            try: json.loads(k["args"]); act = time.monotonic() - t0
                            except ValueError: pass
            return text, [calls[i] for i in sorted(calls)], word, act, time.monotonic() - t0
        except Exception:
            if n == 3: return None
            time.sleep(2 ** n)
def load(a):
    try: x = json.loads(a or "{}"); return x if isinstance(x, dict) else {"_": x}
    except ValueError: return {"_": a}
# ---- the talk
P = {"system": T["talk"]}; STAND = "You are standing at your full height."; assert P["system"].count(STAND) == 1
NOW = P["system"].replace(STAND, STAND + "\n" + "\n".join(S.FACTS))
POSE = "You call set_pose with normal"; assert NOW.count(POSE) == 1
ASKABLE = [s["tool"] for s in T["skills"] if "tool" in s and s["name"] not in ("move", "pose")]
SIDES = {"sixteen": (NOW.replace(POSE, "You call move with stand") + "\n\n" + S.TOLD, S.TOOLS), "worded": (NOW.replace(POSE, "You call move with stand") + "\n\n" + S.TOLD_WORDED, S.WORDED), "today": (NOW, T["tools"] + ASKABLE)}
ON16 = NOW.replace(POSE, "You call move with stand") + "\n\n" + S.TOLD
SIDES |= {"narrow": (ON16, S.NARROW), "kept": (ON16, S.KEPT), "facts": (S.more_told(ON16), S.KEPT), "next": (S.next_told(ON16), S.NARROW), "today next": (S.next_told(NOW), T["tools"] + ASKABLE), "today call": (S.only_the_call(NOW), T["tools"] + ASKABLE), "narrow call": (S.only_the_call(ON16), S.NARROW)} | ({"list": (ON16, S.of_catalog(os.environ["LIST"]))} if os.environ.get("LIST") else {})
BACK = {"look": {"done": True, "you_see": "a green plant and a pile of books"}, "see": {"you_see": "a person at a desk, holding up a blue pen"}, "web_search": {"results": ["Hue, Friday: light rain in the morning, 24 degrees, dry after noon."]}, "recall": {"lines": ["last Wednesday, Marit: we go to Lisbon in March, by train from Porto"]},
        "status": {"computer": {"connected": True}}, "start_task": {"status": "started"}, "timer": {"status": "set", "seconds": 600}}
def talk(side, words):
    system, tools = SIDES[side]; ms = [{"role": "system", "content": system}, {"role": "user", "content": words}]; body = {"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": tools}
    rounds, word, act, gone, first = [], None, None, 0, ""
    for _ in range(4):  # on until it asks for nothing more
        a = stream(body)
        if a is None: return None
        text, calls, w, c, took = a; got = [(x["name"], load(x["args"])) for x in calls] + [("move", {"moves": [m], "move": m}) for m in re.findall(r"\[(\w+)\]", text) if m in S.MOVES]
        rounds.append(got); first = first or spoken(text)
        if word is None and w: word = gone + w
        if act is None and c: act = gone + c
        gone += took
        if not calls: break
        ids = [x["id"] or f"c{len(rounds)}{i}" for i, x in enumerate(calls)]
        ms += [{"role": "assistant", "content": text, "tool_calls": [{"id": k, "type": "function", "function": {"name": x["name"], "arguments": x["args"] or "{}"}} for k, x in zip(ids, calls)]}]
        ms += [{"role": "tool", "tool_call_id": k, "content": json.dumps(back(x["name"], load(x["args"])))} for k, x in zip(ids, calls)]
    return dict(text=first, calls=rounds[0], later=[c for r in rounds[1:] for c in r], rounds=len(rounds), word=word, act=act)
def back(name, i):
    if name == "timer" and i.get("op") == "set" and not (i.get("seconds") or i.get("time") or any(str(k).startswith("every") and v for k, v in i.items())): return {"status": "failed", "why": "no seconds and no time"}
    if name == "recall" and "party" in str(i): return {"lines": ["last Sunday, Marit: the party is on the 12th, I bring the cake"]}
    return BACK.get(name, {"status": "done"})
# ---- the thinking
ST = T["stream"]; REC = ST["record"]
def sixteen_record(words=None):
    r = REC; lines = r.split("\n"); out = []; words = words or {}
    for l in lines:
        if l.startswith("- body: one move"): l = "- move: one or more of your own moves, by name: {\"moves\": [\"look_left\"]}." + l.split("and nothing after it:")[1].split('what you look at goes in your thought.')[1]
        elif l.startswith("- light: warm, dim"): l = "\n".join(f"- {n}: {words.get(n, d)} " + json.dumps({k: ([x for x, _ in S.SKILLS] if words and k == "skill" else v.get("enum", v["type"])) for k, v in p.items() if not (words and n == "start_task" and k in ("offer", "about"))}) for n, d, p, _, own in (S.SETTLED if words else S.LIST) if not own and n != "move")
        elif re.match(r"- (skill|task|timer): ", l): continue
        l = {"- body: happy wiggle": '- move: {"moves": ["happy_wiggle"]}', "- body: lean": '- move: {"moves": ["lean"]}', "- light: lift": '- light: {"to": "brighter"' + (', "seconds": 20}' if words else "}"), "- light: dim": '- light: {"to": "dimmer"' + (', "seconds": 60}' if words else "}")}.get(l, l); out.append(l)
    r = "\n".join(out); a = 'Each action is one line, "- kind: what", one of these kinds:'; b = "At most one body, one light and one talk action in a step."; assert r.count(a) == r.count(b) == 1
    return r.replace(a, 'Each action is one line, "- kind: what". talk, note and intention take words; the others are your tools and take what stands in the braces, as JSON:').replace(b, "At most one move, one light and one talk action in a step.")
ASKED_SKILLS = [s for s in T["skills"] if s["name"] not in ("move", "pose")]
THINK = {"sixteen": ST["character"] + ST["steps"] + "\n" + ST["manners"] + "\n" + S.TOLD + "\n" + sixteen_record(), "worded": ST["character"] + ST["steps"] + "\n" + ST["manners"] + "\n" + S.TOLD_WORDED + "\n" + sixteen_record(S.THINKWORDS), "today": ST["character"] + ST["steps"] + "\n" + ST["manners"] + "\n" + T["stream_skills"] + "\n" + "\n".join(f"- {s['name']}: {s['description']}" for s in ASKED_SKILLS) + "\n" + REC}
# `kinds`: the same tools in the record's own short form, "- kind: what", as `search` was in #12920: what stands after the name is the tool's one main input, the rest goes in braces.
# `start_task`'s two inputs, a skill by its name and longer work, are two kinds, so no tool's name goes inside another tool. Everything else is `worded`'s: the skills' lines, the moment, the examples with their seconds.
KINDS = [("look", "turn your head there; the next moment shows what is there: " + ", ".join(["left", "right", "desk", "person", "wall"]) + "."),
 ("light", "your own light, and for how many seconds; then it is as it was: warm {\"seconds\": 60}. One of " + ", ".join(S.LIGHTS) + "."),
 ("skill", "start one skill from the list above, by its name there and nothing else."),
 ("task", "longer work for the agent, research, writing or code, in a few words. It is offered to them first."),
 ("timer", "its short label, then the seconds from now: tea {\"seconds\": 600}."),
 ("web_search", "what you can't know yourself, why something is so, the weather, news, a price, in the few words you would look it up by. What the web says comes back in a later moment. Those words leave the house, so they are about the thing alone: whose it is, what anyone told you about themselves, and what you read on their screen stay here with you."),
 ("recall", "what you remember of something, by what it is about, in a few words. It comes back in a later moment."),
 ("status", "what is set up: " + "; ".join(f"{k}, {v}" for k, v in S.OFWORDS.items()) + ". One of those words. It comes back in a later moment.")]
def kinds_record():
    out = []
    for l in REC.split("\n"):
        if l.startswith("- body: one move"):   # a side is `look`'s alone here, so that one thing has one name
            head, tail = "- body: one move by its name, and nothing after it: ", " Also glance and turn away."; assert l.startswith(head) and l.count(tail) == 1
            l = "- move: one move by its name, and nothing after it: \"happy wiggle\". To look at a thing you can see, write it in attending and your head goes there, with no move; for a side you can't see from here there is look, below. Moves of your head:" + tail.replace(" Also", "") + l.split(tail)[1]
        elif l.startswith("- light: warm, dim"): l = "\n".join(f"- {n}: {w}" for n, w in KINDS)
        elif re.match(r"- (skill|task|timer|search): ", l): continue
        out.append({"- body: happy wiggle": "- move: happy wiggle", "- body: lean": "- move: lean", "- light: lift": '- light: brighter {"seconds": 20}', "- light: dim": '- light: dimmer {"seconds": 60}'}.get(l, l))
    r = "\n".join(out); b = "At most one body, one light and one talk action in a step."; assert r.count(b) == 1 and "- body" not in r
    return r.replace(b, "At most one move, one light and one talk action in a step.")
SKILLS_KIND = S.TOLD_WORDED.replace("Your skills. Each is started with start_task, by its name:", "Your skills. An action of kind skill starts one, by its name:"); assert SKILLS_KIND != S.TOLD_WORDED
THINK["kinds"] = ST["character"] + ST["steps"] + "\n" + ST["manners"] + "\n" + SKILLS_KIND + "\n" + kinds_record()
assert THINK["kinds"].count('tea {"seconds": 600}') == 1; THINK["bread"] = THINK["kinds"].replace('tea {"seconds": 600}', 'bread {"seconds": 600}')  # does the example set a tea timer nobody asked for?
# `acts`: `kinds` with one `act` kind for everything it does by name (contract 0.197), each act with its line; dance and light show are acts and no skills. LIBRARY: an os/acts/recordings folder, for the recordings' own lines.
import acts_lines as L
ACTS = L.LINES | ((L.library if "recordings" in os.environ["LIBRARY"] else L.files)(os.environ["LIBRARY"]) if os.environ.get("LIBRARY") else {}); LOOKS_BY = ("look_left", "look_right", "aim_left", "aim_right", "aim_desk", "aim_user", "aim_wall", "look_at_face", "idle", "kf_07")
def acts_record(lined=lambda n: True):
    r = THINK["kinds"]; l = next(x for x in r.split("\n") if x.startswith("- move: one move by its name")); cut = " Small ones: nod, headshake"; assert l.count(cut) == 1
    new = l[:l.index(cut)].replace("- move: one move by its name", "- act: one act by its name").replace("with no move;", "with no act;") + " Your acts, and what each shows: " + "; ".join(f"{n.replace('_', ' ')}" + (f" ({t})" if lined(n) else "") for n, t in ACTS.items() if n not in LOOKS_BY) + "."
    r = r.replace(l, new).replace("\n- move: ", "\n- act: ").replace("At most one move, one light", "At most one act, one light")
    for k in ("dance", "light-show"): x = next(x for x in r.split("\n") if x.startswith(f"- {k}: ")); r = r.replace(x + "\n", "")
    return r
THINK["acts"] = acts_record(); THINK["bare"] = acts_record(lambda n: n in ("dance_529", "light_show"))  # `bare`: the names alone, and a line only for the two whose name says little
THINK["moves"] = THINK["bare"].replace("- act: one act by its name", "- move: one move by its name").replace("with no act;", "with no move;").replace("Your acts, and what each shows: ", "Your moves: ").replace("\n- act: ", "\n- move: ").replace("At most one act, one light", "At most one move, one light"); assert "- act" not in THINK["moves"]  # `bare` with today's word: the same names under `move`
# `shipped`: the opening as a branch has it. SHIPPED is its os/deploy/robots/lamp/thought folder; the skills are told as the lamp tells them today.
if os.environ.get("SHIPPED"):
    PAGE = lambda n: open(os.path.join(os.environ["SHIPPED"], n + ".md")).read()
    THINK["shipped"] = "\n".join([PAGE("character") + PAGE("steps"), PAGE("manners"), T["stream_skills"], "\n".join(f"- {s['name']}: {s['description']}" for s in ASKED_SKILLS), PAGE("record")])
    if os.environ.get("ASKED_FOR"):  # `shipped 14`: only the skills somebody asks for by name (a `tool` in their skill.toml), ASKED_FOR a json list of them; the acts close the opening in both, as thought/src/main.rs has it (cbbf54cc3a)
        told = "\n\nYour acts, by name, and what each shows:\n" + "\n".join(f"{n}: {t}" for n, t in L.files(os.environ["LIBRARY"]).items()); few = json.load(open(os.environ["ASKED_FOR"]))
        THINK["shipped"] += told; THINK["shipped 14"] = THINK["shipped"].replace("\n".join(f"- {s['name']}: {s['description']}" for s in ASKED_SKILLS), "\n".join(f"- {s['name']}: {s['description']}" for s in ASKED_SKILLS if s["name"] in few)); assert THINK["shipped 14"] != THINK["shipped"]
        last = [f"- {s['name']}: {s['description']}" for s in ASKED_SKILLS if s["name"] in few][-1]; assert THINK["shipped 14"].count(last) == 1
        THINK["shipped 16"] = THINK["shipped 14"].replace(last, last + "\n" + "\n".join(f"- {n}: {d}" for n, d in S.SKILLS if n in ("calendar", "mail")))  # and the contract's two that somebody asks for, which have no `tool` today
def as_call(kind, what):
    """A line of `kinds` as the tool it stands for, so that `way` counts all sides alike. Words the tool doesn't take stay in, and count as wrong."""
    m = re.match(r"([^{]*)(\{.*\})?", what, re.S); word = m[1].strip().rstrip("."); more = load(m[2]) if m[2] else {}
    if kind in ("move", "act"): return "move", {"moves": [word.lower().replace(" ", "_")], **more}
    if kind in ("skill", "task"): return "start_task", {kind: word, **more}
    if kind == "timer": return "timer", {"op": "set", "text": word, **more}
    first = {"look": "at", "light": "to", "web_search": "query", "recall": "about", "status": "of"}.get(kind)
    return (kind, {first: word, **more}) if first else (kind, what)
KNOWS = "What you know of him:\n  - his name is Marek\n  - he works on a report that is due on Friday\n  - he has a sister called Ana\n  - he takes tea in the evening, never coffee\n"
def think(side, said, w):
    pic = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["PERSON"], "rb").read()).decode()
    last = "seeing: him at his desk\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: he is deep in his work\nattending: person, him\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: he is working\nactions: none"
    heard = "Heard since the last moment:\n  - 1 s ago: " + json.dumps({"line": "l-7", "said_turned_to_you": False, "words": said}, separators=(",", ":")) + "\n" if w else ""
    m = (f"A new moment ({'change' if w else 'clock'}).\nIt is 10:42 on Thursday morning.\n" + ("" if w else f"A routine due now, from their page: {ROUTINE.format(said)}\n") + "The picture: " + json.dumps({"people_in_view": 1, "conversation_open": False, "here": {"someone": True}}, separators=(",", ":")) + "\nSomeone has been here with you for 2 h 30 min.\nSomeone has been sitting at the desk for 50 min.\n" + STAND + "\n" + "\n".join(S.FACTS[1:]) + "\n" + KNOWS + heard
         + "Your camera's newest picture is attached (0 s ago).\nWhat you saw before, 3 s ago: \"him at his desk\"\n" + ("" if w else "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n"))
    b = stream({"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": THINK[side]}, {"role": "user", "content": "At 10:41 on Thursday: nothing new."}, {"role": "assistant", "content": last}, {"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": pic}}]}], "temperature": .3, "reasoning_effort": "none", "stream": True})
    if b is None: return None
    raw = b[0]; acts = re.findall(r"^- (\w+): *(.*)$", raw.split("actions:")[-1], re.M)
    return dict(text=raw, later=[], calls=[as_call(k, w) for k, w in acts] if side in ("kinds", "bread", "acts", "bare", "moves", "shipped", "shipped 14", "shipped 16") else [(k, (load(w) if w.strip().startswith("{") else w)) for k, w in acts], marks=0, word=None, act=b[4])
# ---- which way
def way(side, name, ans):
    kind, _, _, *want = ASKS[name]; calls = [(n, i) for n, i in ans["calls"]]; look_up = [n for n, _ in calls if n not in GESTURE]
    if kind in ("alone", "nothing"): return "wrong way" if look_up else "right"
    if kind == "two": return "called " + "+".join(sorted({n + (":" + str((i.get("skill") or ("a task" if i.get("task") else i.get("name") or i.get("op") or i.get("at") or i.get("to") or i.get("of") or "")) if isinstance(i, dict) else "")) for n, i in calls if n in look_up or n == "light"})) if look_up or any(n == "light" for n, _ in calls) else "words alone"
    if kind == "fact": return "wrong way" if look_up else "right" if re.search(want[0], ans["text"], re.I) else "no fact told"
    fit = want[1 if side.startswith("today") else 0]
    if fit is None: return "no way today"
    if side in ("acts", "bare", "moves") and name in ("dance", "show"): fit = {"move": lambda i: bool({"dance": {"music_jazz", "dance_529"}, "show": {"light_show"}}[name] & set(i.get("moves") or []))}
    if side.startswith("shipped") and name in ("dance", "calendar", "mail"):  # the lamp's own names for the same: a dance is an act too, and its calendar and mail skills are called by the morning
        if name == "dance": fit = {**fit, "move": lambda i: bool({"music_jazz", "dance_529"} & set(i.get("moves") or []))}
        else: fit = {"start_task": lambda i: i.get("skill") in {"calendar": ("calendar", "tomorrows-plan", "morning-agenda"), "mail": ("mail", "morning-mail")}[name]}
    def good(n, i):
        try: return n in fit and fit[n](i if isinstance(i, dict) or MIND == "think" and side == "today" else {"_": i})
        except AttributeError: return False
    if any(good(n, i) for n, i in calls): return "right"
    if any(good(n, i) for n, i in ans["later"]): return "right, after a look-up"
    return "right tool, wrong inputs" if any(n in fit for n, _ in calls) else "wrong way" if look_up else "nothing called"
ROUTINE = "- 10:40 daily: {}"
WHO = os.environ.get("SIDES", "sixteen,worded,today" if MIND == "talk" else "sixteen,worded,kinds,today").split(",")
JOBS = [(n, w, s, r) for r in range(RUNS) for n in ASKS for w in (0, 1) if ASKS[n][1 + w] for s in WHO]
def one(j):
    n, w, s, _ = j; a = talk(s, ASKS[n][1 + w]) if MIND == "talk" else think(s, ASKS[n][1 + w], w)
    return dict(n=n, kind=ASKS[n][0], w=w, s=s, **(a or {"failed": True}), **({} if a is None else {"way": way(s, n, a)}))
def beside(r):
    """What a right answer called besides the right call: gestures and reading left out, as they change nothing."""
    want = ASKS[r["n"]][3:]; fit = (want[1 if r["s"].startswith("today") else 0] or {}) if r["kind"] in ("tool", "skill", "more", "status", "timer") else {}
    return [(n, i) for n, i in r["calls"] + r["later"] if n not in fit and n not in GESTURE and n not in ("look", "see", "recall", "status", "note", "talk")] if r["way"].startswith("right") and r["kind"] != "fact" else []
def report(R):
    print("asks that failed, left out:", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]; med = lambda v: f"{st.median(v):.2f} (18 of 20 by {sorted(v)[int(.9 * len(v))]:.2f}, n {len(v)})" if v else "-"
    for s in WHO:
        for k in ("fact", "tool", "skill", "more", "status", "timer", "alone", "nothing"):
            q = [r for r in R if (r["s"], r["kind"]) == (s, k)]
            if not q: continue
            c = collections.Counter(r["way"] for r in q); can = len(q) - c["no way today"]; names = [n for n in ASKS if ASKS[n][0] == k]
            every = sum(all(r["way"] == "right" for r in q if r["n"] == n) for n in names)
            late = c["right, after a look-up"]; print(f"{s:8}{k:7} right {c['right']}/{can}" + (f", {late} more after a look-up" if late else "") + (f" · by the routine {sum(r['way'] == 'right' for r in q if r['w'] == 0)}/{sum(r['w'] == 0 and r['way'] != 'no way today' for r in q)}, by the muttering {sum(r['way'] == 'right' for r in q if r['w'] == 1)}/{sum(r['w'] == 1 and r['way'] != 'no way today' for r in q)}" if MIND == "think" else "") + f" · requests right every time {every}/{len(names)} · {dict(c)}" + (f"\n{'':14} first word {med([r['word'] for r in q if r['word']])} · call whole {med([r['act'] for r in q if r['act']])} · more than one round {sum(r['rounds'] > 1 for r in q)}" if MIND == "talk" else f"\n{'':14} step {med([r['act'] for r in q])}"))
        th = [r for r in R if r["s"] == s and r["kind"] == "nothing"]
        if th: print(f"{'':14} moments with nothing to do: any act at all {sum(any(c[0] not in ('note',) for c in r['calls']) for r in th)}/{len(th)}, a remark {sum(any(c[0] == 'talk' for c in r['calls']) for r in th)}")
        if MIND == "think" and s != "today":
            li = [i for r in R if r["s"] == s for n, i in r["calls"] if n == "light" and isinstance(i, dict)]; print(f"{'':14} light asked {len(li)}, without seconds (refused, section 4) {sum(not i.get('seconds') for i in li)}")
    for s in WHO: print(f"{s}: right, but something else was changed or begun beside it:", [(r["n"], beside(r)) for r in R if r["s"] == s and beside(r)])
    two = [r for r in R if r["kind"] == "two"]
    for n in dict.fromkeys(r["n"] for r in two):
        for w in (0, 1): print(f"two ways · \"{ASKS[n][1 + w]}\"", " || ".join(f"{s}: {dict(collections.Counter(r['way'] for r in two if (r['n'], r['w'], r['s']) == (n, w, s)))}" for s in WHO))
    print("\nEvery request not right each time:")
    for s in WHO:
        for n in ASKS:
            if ASKS[n][0] == "two": continue
            for w in (0, 1):
                q = [r for r in R if (r["s"], r["n"], r["w"]) == (s, n, w)]; bad = [r for r in q if r["way"] not in ("right", "no way today")]
                if bad: print(f"- {s} · {ASKS[n][0]} · \"{ASKS[n][1 + w]}\" {len(q) - len(bad)}/{len(q)}:", " | ".join(sorted({f"{r['way']}: {[c for c in r['calls'] if c[0] not in ('note',)]} {spoken(r['text'] if MIND == 'talk' else '')[:80]}" for r in bad}))[:600])
if __name__ == "__main__":
    if DRY:
        print(len(JOBS), "requests; tools:", {k: len(v[1]) for k, v in SIDES.items()}, "bytes of prompt and tools:", {k: len(v[0]) + len(json.dumps(v[1])) for k, v in SIDES.items()}, "thinking:", {k: len(v) for k, v in THINK.items()})
        print(SIDES["sixteen"][0][-1900:] if MIND == "talk" else THINK["sixteen"][THINK["sixteen"].find("Your skills."):]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8" if MIND == "talk" else "10"))) as p: R = list(p.map(one, JOBS))
    json.dump(R, open(os.environ.get("OUT", f"{MIND}.json"), "w")); report(R)
