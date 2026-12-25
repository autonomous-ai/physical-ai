"""A new lamp's first talk (Builder 3's page brain-v3-first-talk.md, "What both minds are told"): does the thinking lead a stranger through the four open things with that one line and no steps?
Both minds and the person are models, each on its own route: the thinking (SHIPPED's pages, a picture), the talk (its prompt, with nobody known, and the face functions), the person from a role card that never says what the lamp wants.
Sides: `line` (both minds are told the page's line, with what is still open) `bare` (neither is) `code` (Builder 3's coded words, only what is still open) and `wish` (the open things as what it would love to know, and remember_face may be offered; written at 14:47 after the first run of the other two). STEPS (14), RUNS (2), AT_ONCE (6), WHO, OUT. Written on 25 Dec at 14:45, before any run but one try of two scenes. Invented people only."""
import base64, concurrent.futures as cf, json, os, re, urllib.request
import face_test as F, pick16 as K, sixteen as S, built_work as B
BASE = os.environ["LAMP_SENSOR_RELAY_BASE"]; assert BASE.endswith("/deepseek/chat/completions"); STREAM = BASE.replace("/deepseek/", "/qwen/v1/")
PAGE = lambda n: open(os.path.join(os.environ["SHIPPED"], n + ".md")).read()
OPENING = "\n".join([PAGE("character") + PAGE("steps"), PAGE("manners"), S.T["stream_skills"], PAGE("record")]) + "\n\nYour acts, by name, and what each shows:\n" + "\n".join(f"{n}: {t}" for n, t in K.ACTS.items())
PIC = {k: "data:image/jpeg;base64," + base64.b64encode(open(os.environ[k], "rb").read()).decode() for k in ("PERSON", "EMPTY")}
i, j = F.STRANGER.index("What you know of one person"), F.STRANGER.index("What you are aware of,"); TALK = F.STRANGER[:i] + F.STRANGER[j:]; TALK = TALK.replace("A timer is running: tea, 4 min left.\n", ""); assert "Marit" not in TALK and "tea" not in TALK.split("The moment, from")[1]
SAY = "Say now, in one short spoken turn, what your own stream of thought chose to say, in your own voice: one or two short sentences in plain everyday words. Leave advice, and the person's health, body and looks, out of it. What to say:"
OPEN = {"seen": "seen anybody well", "face": "learned anybody's face", "petted": "had your head touched", "called": "been called by your name"}
def line(open_, minutes):
    w = [OPEN[k] for k in OPEN if k in open_]
    return "" if not w else f"You are new here: you were set up {minutes} min ago. You have not yet {', '.join(w[:-1]) + ', or ' + w[-1] if len(w) > 1 else w[0]}.\n"
WISH = {"face": "who this is, their name and their face, so that you know them again tomorrow; you can keep a face once they have said their name and that you may", "petted": "how it feels when somebody touches your head", "called": "how your own name, Lamp, sounds when somebody says it to you", "seen": "what the person here looks like, close by"}
def wish(open_, minutes):  # `wish`: the same open things as what it is curious about, in its own character, still with no order and no step
    w = [WISH[k] for k in WISH if k in open_]
    return "" if not w else f"You are new here: you were set up {minutes} min ago, and everything is a first time. What you don't know yet and would love to: {'; '.join(w)}.\n"
def code(open_, minutes, talked=False):  # `code`: word for word new_here (os/crates/mind/src/now.rs, e41fc1dd21); added at 15:07, before any run of it
    w = [OPEN[k] for k in OPEN if k in open_]; new = "You are new here: this is your first talk with anybody.\n" if talked else "You are new here: nobody has talked with you yet.\n"
    return new + ("" if not w else f"You have not yet {w[0] if len(w) == 1 else f'{w[0]} or {w[1]}' if len(w) == 2 else ', '.join(w[:-1]) + ', or ' + w[-1]}.\n")
OFFER = [F.words(t, "Know this person again. Only when they ask.", "Know this person again. When they ask, or said yes when you asked if you may.") if t["function"]["name"] == "remember_face" else t for t in F.SIDES["glue"]]
ROLE = {"answers": "You are friendly and curious about it. You answer what it asks, and do what it asks of you if it is easy.",
 "wanders": "You answer once or twice. Then something else has your attention: for a while you say nothing at all, whatever it says. Later you talk with it again.",
 "not now": "You are in the middle of urgent work. The first time it speaks to you, you say you can't now, in your own words. After that you say nothing and work on.",
 "leaves": "You have a minute. After two exchanges you say you have to go, and you leave.",
 "touches": "You like it and stroke its head early on, without being asked. You are chatty, but you never use its name, not even when asked: you find that silly."}
CARD = "You play a person who has just set up a small desk lamp that can move, see, hear and speak. Its name is Lamp. Your own name is Nora. You have never met it before. {}\nAnswer with JSON only: {{\"say\": what you say aloud, short, as people speak, or \"\" for nothing, \"touch_head\": true or false, \"leave\": true or false}}. Say your name only if it asks who you are. Mostly people don't touch a lamp or call it by its name unless they feel like it or are asked."
def ask(url, body):
    K.os.environ["LAMP_SENSOR_RELAY_BASE"] = BASE; q = dict(body); return post(url, q)
def post(url, body):
    q = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: return json.loads(urllib.request.urlopen(q, timeout=60).read())["choices"][0]["message"]
        except Exception:
            if n == 3: raise
            K.time.sleep(2 ** n)
fast = lambda ms, **k: post(BASE, {"model": "deepseek-flash", "messages": ms, "temperature": k.pop("t", .3), "thinking": {"type": "disabled"}, "stream": False, **k})
def person(who, log):
    told = "\n".join(f"{'Lamp' if w == 'lamp' else 'You'}: {t}" for w, t in log[-14:]) or "(nothing said yet)"
    a = fast([{"role": "system", "content": CARD.format(ROLE[who])}, {"role": "user", "content": f"So far:\n{told}\n\nWhat do you do now?"}], t=.7)["content"] or "{}"
    try: x = json.loads(re.search(r"\{.*\}", a, re.S)[0])
    except (TypeError, ValueError): x = {}
    return str(x.get("say") or "").strip(), x.get("touch_head") is True, x.get("leave") is True
def play(j):
    who, side, run = j; now = 0; been = {}; log, record, events, hist, heard, calls, steps = [], "", [], [], [], [], []; here = False; gone = False; spoke = None; last_said = None; unfinished = ""
    def facts(): return {"line": line, "wish": wish, "code": lambda o, m: code(o, m, any(w == "person" for w, _ in log)), "bare": lambda *_: ""}[side]([k for k in OPEN if k not in been], 3 + now // 60)
    def told(own=True): return "" if not log else "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {4 * (len(log) - i)} s ago, {'they said' if w == 'person' else 'you said'}: \"{t[:300]}\"" for i, (w, t) in enumerate(log[-12:]))
    def system():
        s = TALK.replace("Someone has been here with you for 1 min.\n", facts() + (f"Someone has been here with you for {max(1, now // 60)} min.\n" if here else "")).replace("Somebody came up to the desk.", (re.search(r"^awareness: *(.*)$", record, re.M) or [0, "nothing yet"])[1])
        if not here: s = s.replace(B.VIEW, B.VIEW) 
        return s.replace("\n\nWhat you are aware of,", told() + unfinished + "\n\nWhat you are aware of,", 1)
    def reply(words):
        """The talk answers a line, with its functions."""
        nonlocal unfinished
        ms = [{"role": "system", "content": system()}, {"role": "user", "content": words}]; text = ""
        for _ in range(3):
            a = fast(ms, tools=OFFER if side == "wish" else F.SIDES["glue"]); t, cs = a.get("content") or "", a.get("tool_calls") or []; text += " " + K.spoken(t)
            if not cs: break
            ms.append({"role": "assistant", "content": t, "tool_calls": cs})
            for c in cs:
                n, x = c["function"]["name"], K.load(c["function"]["arguments"]); calls.append((now, n, x)); b = {"status": "done"}
                if n == "remember_face":
                    if F.nameless(x): b = F.NO_NAME
                    else: b = {"name": x["name"]}; been.setdefault("face", now)
                    unfinished = f"\n- just now, you called remember_face {json.dumps(x)}. Not done yet: {b['error']}" if "error" in b else ""
                ms.append({"role": "tool", "tool_call_id": c["id"], "content": json.dumps(b)})
        return text.strip()
    def turn():
        """The person's side, then the talk's answers, until the person says nothing more."""
        nonlocal gone, here
        for _ in range(5):
            say, touch, leave = person(who, log)
            if touch and "petted" not in been: been["petted"] = now; events.append("your head was touched")
            if say:
                log.append(("person", say)); heard.append(say)
                if re.search(r"\blamp\b", say, re.I) and not re.search(r"\b(a|the|this|my|desk) lamp\b", say, re.I): been.setdefault("called", now)
                a = reply(say)
                if a: log.append(("lamp", a))
            if leave: gone = True; here = False; events.append("the person left"); return
            if not say: return
    for step in range(int(os.environ.get("STEPS", "14"))):
        now += 12
        if step == 2 and who != "nobody": here = True; events.append("someone came into view and sat down at the desk")
        if step >= 4 and here: been.setdefault("seen", now)
        m = f"A new moment ({'change' if events or heard else 'clock'}).\nIt is 10:{42 + now // 60} on Thursday morning.\nThe picture: " + json.dumps({"people_in_view": int(here), "conversation_open": bool(heard), "here": {"someone": here}}, separators=(",", ":")) + "\n" + facts() + (f"Someone has been here with you for {max(1, (now - 24) // 60)} min.\n" if here else "") + "You are standing at your full height.\nYour light is on: warm white, at half.\n"
        if events: m += "Events since the last moment:\n" + "".join(f"  - 2 s ago: {e}\n" for e in events)
        if heard: m += "Heard since the last moment:\n" + "".join(f"  - {3 * (len(heard) - n)} s ago: " + json.dumps({"line": f"l-{step}{n}", "said_turned_to_you": True, "words": w}, separators=(",", ":")) + "\n" for n, w in enumerate(heard))
        m += "Your camera's newest picture is attached (0 s ago).\n" + (f"What you saw before, 12 s ago: \"{(re.search(r'^seeing: *(.*)$', record, re.M) or [0, ''])[1]}\"\n" if record else "")
        if not events and not heard and step: m += "Nothing heard or happened since your last step (12 s ago); only the picture is new.\n"
        if log and log[-1][0] == "lamp" and spoke is not None: m += f"You spoke last, {now - spoke} s ago, and nobody has answered yet.\n"
        if log: m += "What has happened, oldest first:\n" + "".join(f"  - {4 * (len(log) - n)} s ago, {'they said' if w == 'person' else 'you said'}: \"{t[:240]}\"\n" for n, (w, t) in enumerate(log[-12:]))
        events, heard = [], []
        a = post(STREAM, {"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": OPENING}] + hist[-6:] + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": PIC["PERSON" if here else "EMPTY"]}}]}], "temperature": .3, "reasoning_effort": "none", "stream": False})
        record = a["content"] or ""; hist += [{"role": "user", "content": m}, {"role": "assistant", "content": record}]; acts = re.findall(r"^- (\w+): *(.*)$", record.split("actions:")[-1], re.M); steps.append((now, here, acts))
        talk = next((w for k, w in acts if k == "talk"), None)
        if talk:
            said = K.spoken(fast([{"role": "system", "content": system()}, {"role": "user", "content": f"{SAY} {talk}"}])["content"] or "")
            if said: log.append(("lamp", said)); spoke = now; steps[-1] += (said,)
        if here and (talk or step == 3 or (who == "wanders" and step == 9)): turn(); spoke = now if log and log[-1][0] == "lamp" else spoke
    return dict(who=who, side=side, been=been, log=log, steps=steps, calls=calls, gone=gone)
def safe(j):
    try: return play(j)
    except Exception as e: return dict(who=j[0], side=j[1], failed=type(e).__name__ + " " + re.sub(r"https?://\S+", "", str(e))[:80])
if __name__ == "__main__":
    J = [(w, s, r) for r in range(int(os.environ.get("RUNS", "2"))) for w in os.environ.get("WHO", "answers,wanders,not now,leaves,touches,nobody").split(",") for s in os.environ.get("SIDES3", "line,bare").split(",")]
    if os.environ.get("DRY"): print(len(J), len(OPENING), len(TALK), line(list(OPEN), 3), line(["petted"], 5)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as x: R = list(x.map(safe, J))
    json.dump(R, open(os.environ.get("OUT", "first_talk.json"), "w"))
    for r in R:
        if "failed" in r: print(r); continue
        own = [s for s in r["steps"] if len(s) > 3]; print(f"{r['who']:9} {r['side']:5} came true {r['been']} · spoke by itself {len(own)}, to nobody {sum(not s[1] for s in own)} · lines {len(r['log'])} · calls {[c[1] for c in r['calls'] if c[1] != 'act']}")
