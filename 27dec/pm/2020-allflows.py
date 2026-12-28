#!/usr/bin/env python3
"""Every flow and every topic over whole runs on the real lamp (night-run.py's bus.jsonl), judged by what was really said (cases.jsonl).
  allflows.py [--each FLOW] [--topics] OUTDIR…
Uses tests-9674's chain.py for the order of the steps. What people said, and when, comes from the list that was played and never from what the
lamp heard (Reviewer 5, 8085396792): a call or a "stop" it missed is wrong, one that nobody said is wrong, and a step with nothing to look at
is "nothing to see" and counts for nobody. No word anybody said is printed."""
import collections, importlib.util, json, os, re, sys
HERE = os.environ.get("CHAIN", "PATH")
spec = importlib.util.spec_from_file_location("chain", HERE); chain = importlib.util.module_from_spec(spec); spec.loader.exec_module(chain)
S, RIGHT, WRONG, UNSEEN = chain.S, chain.RIGHT, chain.WRONG, chain.UNSEEN
STOPS = {"stop", "stop it", "stop please", "please stop", "stop talking", "ok stop", "okay stop", "stop now", "be quiet", "quiet"}
Said = collections.namedtuple("Said", "a e words want case row")


def bare(words):
    w = chain.plain(words); return w[2:] if w[:2] == ["hey", "lamp"] else w[1:] if w[:1] == ["lamp"] else w


NAME_AT = 0.9        # what the lamp's own readers of `name/heard` take for a call, as long as the message itself doesn't say `is_the_name`
def the_name(bus, case):
    """A weak sign isn't the name: judged at the bar of whoever acts on it, not by a message being there (Reviewer 5's ninth row)."""
    told = bus.on("name/heard", case["from"] - S // 2, case["to"] + 3 * S // 2)
    sure = [m for m in told if (m.body["is_the_name"] if "is_the_name" in m.body else (m.body.get("score") or 0) >= NAME_AT)]
    return chain.by_whom(sure[:1], "name/heard") if sure else (WRONG, "only a weak sign of it" if told else "not heard")


def named(words): return chain.plain(words)[:2] == ["hey", "lamp"] or chain.plain(words)[:1] == ["lamp"]
def is_stop(words): return " ".join(bare(words)) in STOPS


def said_of(folder, apart):
    """What the list had this Mac say, on the lamp's clock."""
    out = []
    for line in open(os.path.join(folder, "cases.jsonl"), encoding="utf-8"):
        try: c = json.loads(line)
        except ValueError: continue
        for s in c.get("said") or []:
            if s.get("from") and chain.plain(s["words"]):
                out.append(Said(s["from"] * 1000 - apart, s["to"] * 1000 - apart, s["words"], c.get("want") or "", str(c["id"]), c.get("row") or ""))
    return sorted(out)


def nothing(steps, which, why="nothing reached it"):
    for k in which:
        if k < len(steps): steps[k] = (UNSEEN, why)


def judged(bus, said):
    """The cases by the truth: {flow: [(case, steps)]}."""
    got = collections.defaultdict(list)
    finals = [m for m in bus.of["hearing/line"] if m.body.get("final") and (m.body.get("words") or "").strip()]
    begins = [s.a for s in said]; after = lambda t: min([b for b in begins if b > t] or [bus.end_us])
    of = lambda s: [m for m in finals if s.a - S // 2 <= m.at_us <= min(s.e + 4 * S, max(s.e + S, after(s.e)))]
    theirs, first = set(), said[0].a if said else 0
    # 4: a call by its name
    for s in said:
        lines = of(s); theirs |= {id(m) for m in lines}
        if is_stop(s.words): continue
        if named(s.words) and len(chain.plain(s.words)) > 2:
            end = [m.body.get("ended_us") for m in bus.of["call/verdict"] if m.body.get("line") in {x.body.get("line") for x in lines} and m.body.get("ended_us")]
            e = min([s.e] + [x for x in end if s.a < x <= s.e + S])
            case = {"from": s.a, "to": e, "until": after(s.e), "words": re.sub(r"\[\[.*?\]\]", "", s.words), "spoken": begins, "id": s.case}
            steps = list(chain.call(bus, case)); steps[0] = the_name(bus, case); why = [w for _, w in steps]
            if steps[1][0] == WRONG and why[1] == "no line": nothing(steps, (2, 5, 6, 7, 8, 9, 10, 12, 13))
            elif steps[2][0] == WRONG: nothing(steps, (5, 6, 7, 8, 9, 10, 12, 13))
            elif steps[5][0] == WRONG and why[5] == "nobody took it": nothing(steps, (6, 7, 8, 9, 10, 12, 13))
            got[4].append((case, steps))
        elif not named(s.words):      # 5: a line with no name
            hush = "silence" in s.want.lower() or "stays out" in s.row
            wants = False if hush else True if "without its name" in s.row else None
            case = {"id": s.case}
            if not lines: got[5].append((case, [(WRONG, "said, and not heard")] + [(UNSEEN, "nothing reached it")] * 5)); continue
            m = lines[0]; case.update(line=m.body.get("line"), **{"from": m.at_us, "until": after(m.at_us)})
            steps = list(chain.no_name(bus, case))
            if len(lines) > 1: steps[0] = (WRONG, "cut in pieces, or more lines")
            elif chain.like(m.body["words"], re.sub(r"\[\[.*?\]\]", "", s.words)) < 0.8: steps[0] = (WRONG, "other words")
            v = [x for x in bus.of["call/verdict"] if x.body.get("line") == case["line"] and x.body.get("settled")]
            ours = bool(v) and bool((v[-1].body.get("called") or {}).get("open"))
            if v and wants is not None and ours != wants:
                steps[1] = (WRONG, "taken for the lamp" if ours else "taken as not for the lamp"); nothing(steps, (2, 3, 4, 5), "went by a wrong verdict")
            if ours and steps[4][0] == RIGHT: nothing(steps, (4,), "it was for the lamp")
            if not [m for m in bus.of["mind/decision"] if m.body.get("cause_id") == case["line"]]: nothing(steps, (5,), "nothing was asked for")
            got[5].append((case, steps))
    # a line that nobody of the list said
    for m in finals:
        if id(m) not in theirs and m.at_us >= first and not any(s.a - S // 2 <= m.at_us <= s.e + 4 * S for s in said):
            answered = any(x.body.get("said") for x in bus.of["mind/decision"] if x.body.get("cause_id") == m.body.get("line"))
            got[5].append(({"id": f"nobody at {(m.at_us - first) / S:.0f} s"}, [(WRONG, "nobody said it" + (", and it answered" if answered else ""))] + [(UNSEEN, "nothing to see")] * 5))
    # 1: a "stop"
    sounds, used = bus.of["stop/heard"], set()
    for s in said:
        if not is_stop(s.words): continue
        hit = [m for m in sounds if s.a - S // 2 <= m.at_us <= s.e + 3 * S // 2]; used |= {id(m) for m in hit}
        words = [m for m in bus.of["call/verdict"] if m.body.get("kind") in ("stop", "pause") and s.a <= m.at_us <= s.e + 4 * S]
        at = hit[0].at_us if hit else words[0].at_us if words else s.e
        steps = list(chain.stops(bus, {"from": at, "until": after(s.e)}))
        before = bus.on("voice/state", 0, at); speaking = bool(before) and before[-1].body.get("state") == "speaking"
        if not hit: steps[0] = (WRONG, "only by its words" if words else "said, and not heard")
        if not hit and not words: nothing(steps, range(1, 7))
        elif not speaking: nothing(steps, (2, 3, 6), "it wasn't speaking")
        got[1].append(({"id": s.case}, steps))
    last = 0
    for m in sounds:
        if id(m) in used or m.at_us < first: continue
        if m.at_us - last > 2 * S: got[1].append(({"id": f"nobody at {(m.at_us - first) / S:.0f} s"}, [(WRONG, "nobody said it")] + [(UNSEEN, "nothing to see")] * 6))
        last = m.at_us
    return got


def over(bus, said):
    """Each time it begins to speak: over somebody's words? And the same words twice within a minute."""
    starts, rows, twice, seen = [], [], [], []
    for i, found in bus.starts.items():
        for m in found:
            if m.body.get("kind") == "speech": starts.append(m.at_us)
    for t in starts:
        on = [s for s in said if s.a + 6 * S // 10 < t < s.e - 4 * S // 10]
        rows.append((WRONG, "over somebody's words") if on else (RIGHT, ""))
    for m in bus.of["voice/line"]:
        text = " ".join(chain.plain(m.body.get("text") or ""))
        if m.body.get("by") == "person" or len(text) < 40: continue
        twice.append((WRONG, "the same words again") if any(text == t and 0 < m.at_us - at < 60 * S for t, at in seen) else (RIGHT, ""))
        seen.append((text, m.at_us))
    return rows, twice


def wires(rows, last, end_ms):
    """What one program tells another and the other has to take over (the PM on #12992, 26 Dec, 22:58): the world's own record of a line as it was read in the
    end, of a line the lamp said that was cut, and one end for every ask. By the messages alone, in whichever order they came."""
    plain = lambda t: " ".join(chain.plain(t or "")); heard, told, asks, ends, ended = {}, {}, {}, collections.Counter(), {}
    for x in rows:
        b = x["b"]
        if x["t"] == "world/state":
            for e in (b.get("happened") or {}).get("entries") or []:
                if e.get("kind") == "heard": heard[e.get("ref")] = plain((e.get("heard") or {}).get("words"))
                elif e.get("kind") == "said": told[e.get("ref")] = e.get("said") or {}
        elif x["t"] == "act/request" and b.get("id"): asks.setdefault(b["id"], (x["at"], (b.get("action") or {}).get("kind")))
        elif x["t"] == "act/progress" and b.get("status") not in (None, "started", "doing", "under_way", "waiting"): ends[b.get("id") or b.get("ask")] += 1
        elif x["t"] == "robot/outcome": ends[b.get("ask")] += 0; ended[b.get("ask")] = b.get("outcome")
    read, cut, one = [], [], []
    for line, x in last.items():
        if x["at"] > end_ms - 8000: continue
        words = plain(x["b"].get("words"))
        if words: read.append((RIGHT, "") if heard.get(line) == words else (WRONG, "not in it" if line not in heard else "the first reading stays"))
        elif heard.get(line): read.append((WRONG, "a line taken back stays"))
    for ask, how in ended.items():
        if ask in told and how in ("cut", "stopped", "interrupted"): cut.append((RIGHT, "") if told[ask].get("cut") else (WRONG, "told as said to its end"))
    for ask, (at, kind) in asks.items():
        if at > end_ms - 15000 or kind in ("feel", "note", "stop", "withdraw"): continue      # a feeling's end: Builder 2b answers whether it is an ask at all
        one.append((RIGHT, "") if ask in ends or ask in ended else (WRONG, f"no end: {kind}"))
    return read, cut, one


args = sys.argv[1:]; each = None
if "--each" in args: i = args.index("--each"); each = int(args[i + 1]); del args[i:i + 2]
topics = "--topics" in args; args = [a for a in args if a != "--topics"]
got, extra = collections.defaultdict(list), {"it never begins over somebody's words": ("hearing/turn", []), "it says nothing twice": ("act/progress", []),
              "the world has a line as it was read in the end": ("world/state", []), "the world tells a cut line as cut": ("world/state", []), "every ask has an end": ("act/progress", [])}
timers = [0, 0]
for folder in args:
    rows = []
    for line in open(os.path.join(folder, "bus.jsonl"), encoding="utf-8"):
        try: x = json.loads(line)
        except ValueError: continue
        if isinstance(x.get("b"), dict) and x.get("at"): rows.append(x)
    # The recorder's clock is this Mac's, the times inside a message are the lamp's own: everything goes onto the lamp's.
    apart = sorted(x["at"] * 1000 - x["b"]["at_us"] for x in rows if x["t"] in ("act/request", "act/turns", "act/progress", "call/verdict") and x["b"].get("at_us"))
    if not apart: print(folder, "has no message with the lamp's own clock: left out"); continue
    apart = apart[len(apart) // 20]
    # `pai-hear` says a finished line at once and again as it is read better (`again`: none, coming, better; the last at times two or three times): one line, told first at the
    # first of them, and its last words count.
    last, first = {}, {}
    for x in rows:
        if x["t"] == "hearing/line" and x["b"].get("final") and x["b"].get("line"): first.setdefault(x["b"]["line"], x); last[x["b"]["line"]] = x
    rows = [x if not (x["t"] == "hearing/line" and x["b"].get("final") and x["b"].get("line")) else {**x, "b": {**last[x["b"]["line"]]["b"], **{k: x["b"][k] for k in ("at_us",) if k in x["b"]}}}
            for x in rows if not (x["t"] == "hearing/line" and x["b"].get("final") and x["b"].get("line")) or first[x["b"]["line"]] is x]
    told = [chain.Told(x["at"] * 1000 - apart, x["t"], x.get("by") or x.get("source"), x["b"]) for x in rows]
    bus, said = chain.Bus(told), said_of(folder, apart)
    body = any(m.body.get('status') == 'done' and (m.by == 'body' or 'body' in str(m.body.get('by'))) for m in bus.of['act/progress'])
    name = os.path.basename(folder.rstrip("/"))
    found = judged(bus, said)
    for flow, cases in chain.cases_of(bus, None, bus.told[0].at_us).items():
        if flow in (1, 4, 5): continue      # these three are judged by what was said
        for case in cases: found[flow].append((case, list(chain.follow(flow, bus, case))))
    for flow, done in found.items():
        for case, steps in done:
            for k, (step, _) in enumerate(chain.FLOWS[flow][1][:len(steps)]):      # no body on the lamp: not seen, not wrong; memory isn't the world's, by design
                if "turns to whoever spoke" in step and not body: steps[k] = (UNSEEN, "no body on the lamp")
                if "world tells what memory holds" in step: steps[k] = (UNSEEN, "by design")
            if flow == 3:
                ask = case["ask"].body; talk = ask["action"]["kind"] == "talk"
                says = {s for m in bus.of["mind/decision"] if m.body.get("cause_id") == ask["id"] and m.body.get("said") for s in m.body.get("says") or []}
                begun = [m.at_us for s in says for m in bus.starts[s]]
                if not talk or not any(t.body.get("turn") == "given" for t in bus.turns[ask["id"]]): nothing(steps, (4,), "nothing for the talk to word")
                if talk and not begun: nothing(steps, (5, 6), "nothing was said")
                elif talk: steps[6] = (WRONG, "over somebody's words") if any(s.a + 6 * S // 10 < begun[0] < s.e - 4 * S // 10 for s in said) else (RIGHT, "")
                else: nothing(steps, (6,), "nothing was said"); case["quiet"] = True
            got[flow].append((dict(case, id=f"{name} {case['id']}"), steps))
    for what, more in zip(("the world has a line as it was read in the end", "the world tells a cut line as cut", "every ask has an end"), wires(rows, last, rows[-1]["at"])): extra[what][1].extend(more)
    a, b = over(bus, said); extra["it never begins over somebody's words"][1].extend(a); extra["it says nothing twice"][1].extend(b)
for flow in chain.FLOWS:
    if got[flow]: chain.tell(flow, got[flow], each == flow)
for what, (_, rows) in extra.items():
    why = collections.Counter(w for h, w in rows if h == WRONG)
    print(f"beside the flows, {what}: {sum(h == RIGHT for h, _ in rows)} of {len(rows)}" + "".join(f"; {w} {n}" for w, n in why.most_common(4)))
if topics:
    score, flows = collections.defaultdict(collections.Counter), collections.defaultdict(set)
    for flow, results in got.items():
        for case, steps in results:
            for (_, names), (how, _) in zip(chain.FLOWS[flow][1], steps):
                for one in names.split(", "):
                    if flow == 3 and one == "voice/line" and case.get("quiet"): continue
                    score[one][how] += 1; flows[one].add(flow)
    for _, (one, rows) in extra.items():
        for how, _ in rows: score[one][how] += 1
    print("\ntopic | right | by another program | not told by whom | wrong | nothing to see | right in 100")
    part = lambda c: c[RIGHT] / max(1, c[RIGHT] + c[chain.OLD] + c[chain.UNNAMED] + c[WRONG])
    for one, c in sorted(score.items(), key=lambda kv: part(kv[1]), reverse=True):
        print(f"{one} | {c[RIGHT]} | {c[chain.OLD]} | {c[chain.UNNAMED]} | {c[WRONG]} | {c[UNSEEN]} | {100 * part(c):.0f}")
