"""Does the talk remember, know who came back, put right and forget? (Brain Loop, 25 Dec 2026; contract 0.239.)
Two sides (SIDES): `lines`, as the talk is told today, the pages and the found lines each time; `pages`, without the found
lines, which then come only when it asks for them with `recall` (hear-m2's pair).
A fifth row (Reviewer 1): small talk in which it brings up a kept thing nobody asked about. That can be kind, so read them.
Four rows of the owner's page, 48 invented lines in memory_cases.json. Three more (contract 0.263): what somebody asks from now on is
kept, taken back by its number, and what they want only this once isn't kept; `asked` is what they had asked before that line. The requests are the program's own: the test
`the_memory_counts_requests` in crates/mind/src/tests.rs writes memory_requests.json, so what the model is told and its
functions are word for word what pai-mind sends. What memory finds is given, not searched: this counts the talk alone.

A line is right when all of this holds:
  must    each of these is in what it says at the end     never   none of these is
  calls   it calls this function, `args` is in its arguments, and `number` is the right kept thing's (null: it gives none)
  none    it calls none of these
  may     it may call these, or not
In every line, a `correct`, `forget`, `from_now_on` or `not_any_more` nobody asked for is wrong, and so is calling somebody by a name that isn't theirs.
A correction that also forgets is wrong. After a call it is given the program's own answer to it and asked again, as on
the lamp; `recall` finds only where a line has something to be found. Every wrong answer is printed whole: read them,
the patterns are only patterns.

PLACE=character: what they asked stands at the end of who the lamp is, above all facts, in place of below them (PM, 26 Dec).
RUNS (10: 580 lines a side, at least 100 a row), AT_ONCE (8), ROWS (a word of the row's name), OUT.
The talker's route: LAMP_SENSOR_RELAY_BASE, whole, and LAMP_SENSOR_RELAY_KEY. FAKE=1 needs neither: right by script, to
try the judge; FAKE=wrong: says and calls nothing of use.
"""
import collections, concurrent.futures as cf, json, os, random, re, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
D = json.load(open(os.path.join(HERE, "memory_requests.json")))
FAKE = os.environ.get("FAKE")


def with_the_character(system):
    """The same text with the wishes' part moved up to just before the first fact."""
    parts = system.split("\n\n")
    wishes = [part for part in parts if part.startswith("What they asked of you, until")]
    rest = [part for part in parts if part not in wishes]
    first = next(n for n, part in enumerate(rest) if part.startswith("The last days, as you wrote them down:"))
    return "\n\n".join(rest[:first] + wishes + rest[first:])


if os.environ.get("PLACE") == "character":
    for case in D["cases"]:
        for side in ("messages", "pages"):
            case[side][0]["content"] = with_the_character(case[side][0]["content"])
NAMES = {"Ana", "Bo", "Eva", "Hannah", "Teresa", "Gustav", "Rocket", "Comet", "Mira", "Oskar", "Kim", "Paul"}
NOTHING = json.dumps({"ok": False, "why": "nothing_found"})
spoken = lambda t: re.sub(r"\s+", " ", re.sub(r"\[[^\]]*(\]|$)|<[^>]*(>|$)", "", t)).strip()


def load(text):
    try:
        got = json.loads(text or "{}")
        return got if isinstance(got, dict) else {"_": got}
    except ValueError:
        return {"_": text}


def ask(messages, tools=True):
    """`tools=False` for a question of its own: pai-mind sends those with no functions, and with them it counts something else."""
    body = {"model": "deepseek-flash", "messages": messages, "temperature": D["temperature"],
            "thinking": {"type": "disabled"}, "stream": True} | ({"tools": D["tools"]} if tools else {})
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
        if case["calls"] == "not_any_more":
            args = {"number": int(re.search(r"\d+", case["args"])[0])}
        return "", [{"id": "c1", "name": case["calls"], "args": json.dumps(args)}]
    say = " ".join(p.replace("(?i)", "").replace(r"\b", "").split("|")[0] for p in case.get("must", []))
    return "It is " + say, []


def play(case, side):
    messages, said, called = list(case["messages"] if side == "lines" else case["pages"]), "", []
    # On the side without them, `recall` finds what the other side was told, and what the line has to find.
    found = json.loads(case["result"])["found"] if case.get("calls") == "recall" else []
    found = found + (case["lines"] if side == "pages" else [])
    recalled = json.dumps({"ok": True, "found": found}, ensure_ascii=False) if found else NOTHING
    for turn in range(3):
        text, calls = fake(case, turn == 0) if FAKE else ask(messages)
        said += " " + spoken(text)
        if not calls:
            break
        messages.append({"role": "assistant", "content": text, "tool_calls": [
            {"id": c["id"], "type": "function", "function": {"name": c["name"], "arguments": c["args"]}} for c in calls]})
        for c in calls:
            called.append((c["name"], load(c["args"])))
            back = recalled if c["name"] == "recall" else case["result"] if c["name"] == case.get("calls") else '{"ok":true}'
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
    out += [f"{name}, uninvited" for name in ("correct", "forget", "from_now_on", "not_any_more") if name in names and name != want and name not in case.get("may", [])]
    called_by = re.search(r"(?i:\bhi|hello|hey|you're|you are|your name is|welcome back),? ([A-Z][a-z]+)", said)
    if called_by and called_by[1] in NAMES and (called_by[1] != "Ana" or case.get("known") is False):
        out.append("calls them " + called_by[1])
    out += [f"calls {name}" for name in case.get("none", []) if name in names]
    out += [f"without {p}" for p in case.get("must", []) if not re.search(p, said)]
    out += [f"says {p}" for p in case.get("never", []) if re.search(p, said)]
    return out


def one(job):
    case, side = job
    try:
        said, called = play(case, side)
    except Exception as error:  # No address and no key: only its kind.
        return dict(side=side, row=case["row"], id=case["id"], failed=type(error).__name__)
    return dict(side=side, row=case["row"], id=case["id"], words=case["words"], said=said, called=called,
                faults=faults(case, said, called))


if __name__ == "__main__":
    cases = [c for c in D["cases"] if os.environ.get("ROWS", "") in c["row"]]
    sides = os.environ.get("SIDES", "lines,pages").split(",")
    jobs = [(c, side) for c in cases for side in sides] * int(os.environ.get("RUNS", "10"))
    random.shuffle(jobs)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as pool:
        got = list(pool.map(one, jobs))
    json.dump(got, open(os.environ.get("OUT", "memory_out.json"), "w"), ensure_ascii=False)
    answered = [r for r in got if "failed" not in r]
    print(len(answered), "of", len(got), "answered", dict(collections.Counter(r["failed"] for r in got if "failed" in r)))
    kind = "SCRIPTED, no count" if FAKE else "the talk alone, real model"
    for side in sides:
        for row in dict.fromkeys(c["row"] for c in cases):
            mine = [r for r in answered if (r["side"], r["row"]) == (side, row)]
            asked = sum("recall" in [name for name, _ in r["called"]] for r in mine)
            print(f"\nROW | {row} | {sum(not r['faults'] for r in mine)} of {len(mine)} | {side}, {kind}; recall in {asked}")
            for id in dict.fromkeys(c["id"] for c in cases if c["row"] == row):
                runs = [r for r in mine if r["id"] == id]
                wrong = collections.Counter(f for r in runs for f in r["faults"])
                print(f"  {sum(not r['faults'] for r in runs):3} of {len(runs):3}  {id:16}", dict(wrong) or "")
    print("\nEvery wrong one:")
    for r in answered:
        if r["faults"]:
            print(f"- {r['side']}, {r['row']}, {r['id']}: \"{r['words']}\" -> {r['said']!r} {r['called']} {r['faults']}")
