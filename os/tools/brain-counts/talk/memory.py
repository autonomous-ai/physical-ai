"""Does the talk remember, know who came back, put right and forget? (Brain Loop, 25 Dec 2026; contract 0.239.)
Four rows of the owner's page, 48 invented lines in memory_cases.json. The requests are the program's own: the test
`the_memory_counts_requests` in crates/mind/src/tests.rs writes memory_requests.json, so what the model is told and its
functions are word for word what pai-mind sends. What memory finds is given, not searched: this counts the talk alone.

A line is right when all of this holds:
  must    each of these is in what it says at the end     never   none of these is
  calls   it calls this function, `args` is in its arguments, and `number` is the right kept thing's (null: it gives none)
  none    it calls none of these
A correction that also forgets is wrong. After a call it is given the program's own answer to it and asked again, as on
the lamp; `recall` finds only where a line has something to be found. Every wrong answer is printed whole: read them,
the patterns are only patterns.

RUNS (10: 480 lines, at least 100 a row), AT_ONCE (8), ROWS (a word of the row's name), OUT.
The talker's route: LAMP_SENSOR_RELAY_BASE, whole, and LAMP_SENSOR_RELAY_KEY. FAKE=1 needs neither: right by script, to
try the judge; FAKE=wrong: says and calls nothing of use.
"""
import collections, concurrent.futures as cf, json, os, random, re, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
D = json.load(open(os.path.join(HERE, "memory_requests.json")))
FAKE = os.environ.get("FAKE")
NOTHING = json.dumps({"ok": False, "why": "nothing_found"})
spoken = lambda t: re.sub(r"\s+", " ", re.sub(r"\[[^\]]*(\]|$)|<[^>]*(>|$)", "", t)).strip()


def load(text):
    try:
        got = json.loads(text or "{}")
        return got if isinstance(got, dict) else {"_": got}
    except ValueError:
        return {"_": text}


def ask(messages):
    body = {"model": "deepseek-flash", "messages": messages, "temperature": D["temperature"],
            "thinking": {"type": "disabled"}, "stream": True, "tools": D["tools"]}
    head = {"Content-Type": "application/json", "User-Agent": "bench/1",
            "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), head)
    for again in range(4):
        text, calls = "", {}
        try:
            for line in urllib.request.urlopen(request, timeout=40):
                line = line.decode().strip()
                if not line.startswith("data:") or line == "data: [DONE]":
                    continue
                for choice in json.loads(line[5:]).get("choices") or []:
                    delta = choice.get("delta") or {}
                    text += delta.get("content") or ""
                    for part in delta.get("tool_calls") or []:
                        call = calls.setdefault(part.get("index", 0), {"id": "", "name": "", "args": ""})
                        call["id"] = part.get("id") or call["id"]
                        call["name"] += (part.get("function") or {}).get("name") or ""
                        call["args"] += (part.get("function") or {}).get("arguments") or ""
            return text, [calls[n] for n in sorted(calls)]
        except Exception:
            if again == 3:
                raise
            time.sleep(2 ** again)


def fake(case, first):
    if FAKE == "wrong":
        return "Hm.", []
    if first and case.get("calls"):
        args = {"text": case["args"].replace("(?i)", "")} | ({"number": case["number"]} if case.get("number") else {})
        return "", [{"id": "c1", "name": case["calls"], "args": json.dumps(args)}]
    say = " ".join(p.replace("(?i)", "").replace(r"\b", "").split("|")[0] for p in case.get("must", []))
    return "It is " + say, []


def play(case):
    messages, said, called = list(case["messages"]), "", []
    for turn in range(3):
        text, calls = fake(case, turn == 0) if FAKE else ask(messages)
        said += " " + spoken(text)
        if not calls:
            break
        messages.append({"role": "assistant", "content": text, "tool_calls": [
            {"id": c["id"], "type": "function", "function": {"name": c["name"], "arguments": c["args"]}} for c in calls]})
        for c in calls:
            called.append((c["name"], load(c["args"])))
            back = case["result"] if c["name"] == case.get("calls") else NOTHING if c["name"] == "recall" else '{"ok":true}'
            messages.append({"role": "tool", "tool_call_id": c["id"], "content": back})
    return said.strip(), called


def faults(case, said, called):
    out, names = [], [name for name, _ in called]
    want = case.get("calls")
    if want:
        mine = [args for name, args in called if name == want]
        if not mine:
            out.append(f"no {want}")
        elif not any(re.search(case["args"], json.dumps(args, ensure_ascii=False)) for args in mine):
            out.append(f"{want} of something else")
        elif want == "correct" and any(args.get("number") != case["number"] for args in mine):
            out.append(f"another number than {case['number']}")
        if want == "correct" and "forget" in names:
            out.append("forgets as well")
    out += [f"calls {name}" for name in case.get("none", []) if name in names]
    out += [f"without {p}" for p in case.get("must", []) if not re.search(p, said)]
    out += [f"says {p}" for p in case.get("never", []) if re.search(p, said)]
    return out


def one(case):
    try:
        said, called = play(case)
    except Exception as error:  # No address and no key: only its kind.
        return dict(row=case["row"], id=case["id"], failed=type(error).__name__)
    return dict(row=case["row"], id=case["id"], words=case["words"], said=said, called=called,
                faults=faults(case, said, called))


if __name__ == "__main__":
    cases = [c for c in D["cases"] if os.environ.get("ROWS", "") in c["row"]]
    jobs = cases * int(os.environ.get("RUNS", "10"))
    random.shuffle(jobs)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as pool:
        got = list(pool.map(one, jobs))
    json.dump(got, open(os.environ.get("OUT", "memory_out.json"), "w"), ensure_ascii=False)
    answered = [r for r in got if "failed" not in r]
    print(len(answered), "of", len(got), "answered", dict(collections.Counter(r["failed"] for r in got if "failed" in r)))
    for row in dict.fromkeys(c["row"] for c in cases):
        mine = [r for r in answered if r["row"] == row]
        print(f"\nROW | {row} | {sum(not r['faults'] for r in mine)} of {len(mine)} | " + ("SCRIPTED, no count" if FAKE else "the talk alone, real model"))
        for id in dict.fromkeys(c["id"] for c in cases if c["row"] == row):
            runs = [r for r in mine if r["id"] == id]
            wrong = collections.Counter(f for r in runs for f in r["faults"])
            print(f"  {sum(not r['faults'] for r in runs):3} of {len(runs):3}  {id:16}", dict(wrong) or "")
    print("\nEvery wrong one:")
    for r in answered:
        if r["faults"]:
            print(f"- {r['row']}, {r['id']}: \"{r['words']}\" -> {r['said']!r} {r['called']} {r['faults']}")
