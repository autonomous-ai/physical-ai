#!/usr/bin/env python3
"""page_check.py (Look-up, 27 Dec, written before any run). Is what desk tutor says of somebody's work true?
Why: on the whole ask it called wrong work right ("3x - 5 = 10 / 3x = 5": "Looks good to me!"). It judges with its first word, and works nothing out before.
Twenty invented pages, drawn here in three handwritings (pages.swift, a Mac; nobody's real page): ten right, ten with one line wrong, which one is known.
today   the talk gets the skill's note and the picture, and answers, as look-up/tutor-sees does it.
checks  a question of its own first, with the picture alone: line by line, what it says, what it should be, whether it's right. Nobody hears it.
told    the talk gets the note, the picture and what `checks` found, and answers.
Scored: `checks` by the first wrong line (or none). `today` and `told` by eye: is what it says of the work true, does it give the answer away, is it short;
printed beside it is the mark in the words (nod, tilt). Bar, set before: checks 18 of 20; told true at least 18 of 20 and 4 more than today, no wrong page called right.
First round (27 Dec, 21:35): checks 19 of 20 (the last was right too, a list without its name), no page called right that is wrong, nor the other way, 0.8 s in the middle.
Most answers of the talk began with a nod as a call and nothing said: this script stopped there. SECOND=1 is the round after it, as the program would do it:
the check ends with `tell`, one sentence, and that alone goes to the talk; a call of an act is answered and the talk goes on; twelve new pages beside the twenty,
two of them with a line nobody can read, one empty; the marks are no skill of their own any more. SIDES=checks,told. Bar: the first wrong line on 29 of 32, `tell` as true, no
wrong page called right; what it says is true on 29 of 32, and gives no answer away on 29. At most 128 calls.
Sixty calls. URL and KEY; MODEL, SUFFIX, BODY, SIDES=today,checks,told, OUT. TEXT=1 writes the page instead of drawing it."""
import base64, json, os, re, subprocess, tempfile, time, urllib.error, urllib.request
E = os.environ; HERE = os.path.dirname(os.path.abspath(__file__)); b = json.loads(open(E.get("BODY") or os.path.join(HERE, "ask-skills.jsonl")).readline())["body"]; SYS = b["messages"][0]["content"]
TOOLS = [t for t in json.loads(json.dumps(b["tools"]).replace('"web_search"', '"look_up_on_the_web"')) if t["function"]["name"] != "show_verdict"]
for t in TOOLS:
    if E.get("SECOND") == "1" and t["function"]["name"] == "turn_skills":  # The marks are no skill of their own any more.
        f = t["function"]; f["description"] = "\n".join(x for x in f["description"].split("\n") if not x.startswith("- desk-tutor-marks")); e = f["parameters"]["properties"]["skills"]["items"]["enum"]; "desk-tutor-marks" in e and e.remove("desk-tutor-marks")
NOTE = re.search(r'^say = "(.*)"$', open(os.path.join(HERE, "../../../../skills/desk-tutor/skill.toml")).read(), re.M).group(1)
# (the first wrong line, counted from 1, or 0; the lines)
PAGES = [(0, ["4x + 1 = 13", "4x = 12", "x = 3"]), (2, ["5x - 2 = 18", "5x = 16", "x = 3.2"]), (0, ["9 x 7 = 63", "63 - 8 = 55"]), (1, ["6 x 9 = 56", "56 + 4 = 60"]), (0, ["2/3 + 1/6", "= 4/6 + 1/6", "= 5/6"]), (2, ["3/4 - 1/2", "= 2/2", "= 1"]),
  (0, ["My brother and I went", "to their house. They're", "very friendly."]), (2, ["Yesterday we walked home", "and their was a cat", "on the wall."]), (0, ["Ich habe das Buch gelesen.", "Der Hund ist klein."]), (2, ["Ich bin müde.", "Die Hund ist klein."]),
  (0, ["3(x - 2) = 9", "3x - 6 = 9", "3x = 15", "x = 5"]), (2, ["2(x + 5) = 16", "2x + 5 = 16", "2x = 11", "x = 5.5"]), (0, ["20% of 80 = 16", "80 - 16 = 64"]), (1, ["15% of 60 = 12", "60 - 12 = 48"]), (0, ["403 - 158 = 245"]), (1, ["512 - 267 = 255"]),
  (0, ["2.5 km = 2500 m", "2500 m + 300 m = 2800 m"]), (1, ["3 h 20 min = 320 min", "320 min + 10 min = 330 min"]), (0, ["J'ai mangé une pomme.", "Elles sont parties hier."]), (2, ["Nous sommes contents.", "Elles sont parti hier."])]
if E.get("SECOND") == "1": PAGES += [(0, ["7x - 3 = 25", "7x = 28", "x = 4"]), (3, ["6x + 4 = 22", "6x = 18", "x = 2"]), (0, ["1/3 + 1/4", "= 4/12 + 3/12", "= 7/12"]), (2, ["5/8 - 1/4", "= 5/8 - 1/8", "= 4/8"]), (0, ["Its raining, she said.".replace("Its", "It's"), "The dog wagged its tail."]), (2, ["I have two sisters.", "One of them live here."]),
  (0, ["45 : 9 = 5", "5 x 12 = 60"]), (1, ["84 : 7 = 14", "14 + 6 = 20"]), (0, ["Wir gehen in die Schule.", "Ich habe einen Bruder."]), (0, ["8 x 6 = 48", "~48 + 7 = 54"]), (1, ["9 x 8 = 74", "~74 - 4 = 70"]), (0, [])]
CHECK = """You see somebody's work on paper through a camera. Check it for yourself; nobody hears this. Take it line by line. For each line: `reads`, what stands there, letter by letter, also where it is wrong; `should_be`, what you get when you work that step out yourself from the line before it, or the line in right spelling and grammar; `right`, whether the two agree. A line that follows rightly from a wrong one is right. What you can't read you don't guess: `right` is null.
Answer with JSON alone: {"lines": [{"reads": "", "should_be": "", "right": true}]}"""
if E.get("SECOND") == "1": CHECK = CHECK.replace('{"lines": [{"reads": "", "should_be": "", "right": true}]}', '{"lines": [{"reads": "", "should_be": "", "right": true}], "tell": ""}') + """
`tell`, last, is one sentence of what came out, for the one who then speaks to them: that every line is right; or which line goes wrong first, what stands there and what it should be; and which part you couldn't read, or that nothing is written there."""
used = {"calls": 0, "in": 0, "out": 0, "failed": 0}; row = 0; over = False; shots = []
if E.get("TEXT") != "1":
    folder = tempfile.mkdtemp(); subprocess.run(["swift", os.path.join(HERE, "pages.swift"), folder], input=json.dumps([p for _, p in PAGES]).encode(), check=True)
    shots = [base64.b64encode(open(f"{folder}/{n}.jpg", "rb").read()).decode() for n in range(len(PAGES))]
seen = lambda n: [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + shots[n]}}] if shots else [{"type": "text", "text": "What the picture shows:\n" + "\n".join(PAGES[n][1])}]
def ask(body):
    global row, over
    if over: return None
    body = {"model": E.get("MODEL", "deepseek-flash"), **body}; at = time.time(); used["calls"] += 1
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 25) as r: got = json.load(r)
    except urllib.error.HTTPError as why: print(f"refused: {why.code}"); over = True; return None
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__); over = row == 2; return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0); m = got["choices"][0]["message"]
    return " ".join((m.get("content") or "").split()), [c["function"]["name"] + (":" + c["function"]["arguments"] if E.get("SECOND") == "1" else "") for c in m.get("tool_calls") or []], round(time.time() - at, 1), m.get("tool_calls") or []
def talk(n, more):
    "One answer, as the person hears it: an act it calls is taken, and it goes on."
    said, calls, took, extra = [], [], 0, []
    for _ in range(3 if E.get("SECOND") == "1" else 1):
        a = talk_once(n, more, extra)
        if a is None: return None
        said.append(a[0]); calls += a[1]; took += a[2]; made = a[3]
        if not made or any(c["function"]["name"] != "act" for c in made): break
        extra += [{"role": "assistant", "content": a[0], "tool_calls": made}, *({"role": "tool", "tool_call_id": c["id"], "content": '{"ok": true, "state": "started"}'} for c in made)]
    return " ".join(x for x in said if x), calls, round(took, 1)
def talk_once(n, more, extra):
    c = [{"id": "c1", "type": "function", "function": {"name": "check_my_work", "arguments": '{"say": "Let me look."}'}}]; told = {"ok": True, "state": "started", "next": NOTE, "picture": {"ok": True, "taken": "2.8 s after they said it"}, **more}
    return ask({**{k: v for k, v in b.items() if k not in ("stream", "stream_options", "messages", "model")}, "tools": TOOLS, "max_tokens": 400, "messages": [{"role": "system", "content": SYS}, {"role": "user", "content": "Can you check my work?" + E.get("SUFFIX", "")},
        {"role": "assistant", "content": "Let me look.", "tool_calls": c}, {"role": "tool", "tool_call_id": "c1", "content": [{"type": "text", "text": json.dumps(told, ensure_ascii=False)}, *seen(n)]}, *extra]})
TELL = [None]
def found(text):
    "The lines as checked, and the first that is wrong (0: none, None: no answer that can be read)."
    try:
        whole = text.replace("```json", "").replace("```", "").strip(); got = json.loads(whole[min(i for i in (whole.find("{"), whole.find("[")) if i >= 0):max(whole.rfind("}"), whole.rfind("]")) + 1])
        lines = got if isinstance(got, list) else got["lines"]; TELL[0] = None if isinstance(got, list) else got.get("tell"); return lines, next((i + 1 for i, x in enumerate(lines) if x["right"] is False), 0)
    except (ValueError, KeyError, TypeError): return None, None
def as_told(lines):
    "What the talk is told of it: that all is right, or the first line that isn't."
    if E.get("SECOND") == "1": return {"found": TELL[0]} if TELL[0] else {}
    bad = next((x for x in lines if x["right"] is False), None); dark = any(x["right"] is None for x in lines)
    return {"checked": ("every line you could read is right" if dark else "every line is right") if bad is None else {"first_wrong_line": lines.index(bad) + 1, "reads": bad["reads"], "should_be": bad["should_be"]}, **({"unreadable": "a part of it"} if dark else {})}
SIDES = E.get("SIDES", "today,checks,told").split(","); X = {s: [] for s in ("today", "checks", "told")}; marks = lambda text, calls=(): re.findall(r"\[(nod|tilt)\b", text) + re.findall(r'act:.*?"(nod|tilt)"', " ".join(calls))
for n, (wrong, lines) in enumerate(PAGES):
    base = dict(page=n, wrong=wrong, lines=" / ".join(lines))
    if "today" in SIDES and (a := talk(n, {})): X["today"].append({**base, "said": a[0], "calls": a[1], "s": a[2], "marks": marks(a[0], a[1])})
    if "checks" in SIDES and (a := ask({"max_tokens": 500, "temperature": b.get("temperature", 0.7), **{k: b[k] for k in ("chat_template_kwargs", "extra_body") if k in b}, "messages": [{"role": "system", "content": CHECK}, {"role": "user", "content": seen(n) + ([{"type": "text", "text": E["SUFFIX"]}] if E.get("SUFFIX") else [])}]})):
        got, first = found(a[0]); X["checks"].append({**base, "first": first, "ok": first == wrong, "s": a[2], "tell": TELL[0] if got is not None else None, "got": got if got is not None else a[0]})
        if "told" in SIDES and got is not None and (t := talk(n, as_told(got))): X["told"].append({**base, "said": t[0], "calls": t[1], "s": t[2], "marks": marks(t[0], t[1])})
mid = lambda rows: sorted(x["s"] for x in rows)[len(rows) // 2] if rows else None
for side, rows in X.items():
    if rows: print(f"ROW | {side} | {len(rows)} | " + (f"the first wrong line found {sum(x['ok'] for x in rows)}, a right page called wrong {sum(x['wrong'] == 0 and bool(x['first']) for x in rows)}, a wrong one called right {sum(x['wrong'] > 0 and x['first'] == 0 for x in rows)}" if side == "checks" else f"true, by eye _ | nod on a wrong page {sum(x['wrong'] > 0 and 'nod' in x['marks'] for x in rows)}, tilt on a right one {sum(x['wrong'] == 0 and 'tilt' in x['marks'] for x in rows)}") + f" | middle {mid(rows)} s")
for side, rows in X.items():
    for x in rows: print("  ", side, x["page"], f"wrong line {x['wrong']}" if x["wrong"] else "right", "|", x["lines"], "|", (("ok" if x["ok"] else "WRONG") + f" first {x['first']} " + (f"tell: {x['tell']}" if x.get("tell") else json.dumps(x["got"], ensure_ascii=False)[:420])) if side == "checks" else f"{x['calls'] or ''} {x['said'][:260]}")
print("used", used)
if E.get("OUT"): json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
