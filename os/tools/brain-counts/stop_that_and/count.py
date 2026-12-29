#!/usr/bin/env python3
"""count.py : "stop that, and …" in one breath, while a skill's scene has the head down over the desk: does the talk call `stop`, and do the rest too?

    cd os && cargo test -p pai-mind --lib stop_that_and_asked -- --nocapture > LOG; python3 count.py --from-log LOG     takes the talk's questions anew
    python3 count.py --test                                   no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 count.py                  180 answers, two to five calls each, four side by side

Each line is asked in three ways: **today**, as the program sends it; **told**, with one line more in what it knows of now, that the scene is going on
(`What you are doing now`); and **old**, as today, but with the text of `stop` that stood until 28 December and still does in the build on which it was
found, 8a9fa58543. The question is the program's own (`stop_that_and_asked`), and so is each function it has there; the light, the timers, the
skills and what else other programs bring are those of a real lamp, of 27 December (`asked-lights/request.json`).
It is asked on as the program does it (`Mind::answer`, `undone.rs`): what it calls gets "done" back; a function it only writes, "[stop] Okay", is told it as
no call, with a round to make good; and behind its last words it looks back at what it left undone, where it may call all but a stop, an act and its last
words again (`undone::may_follow`). Left out: whether they count on its answer is taken as yes, so the look back comes more often here than on the lamp.
**The first head, 4fee33dcde, had neither the round behind a written function nor that limit, and called "did the rest" what had no rest: its figures don't count.**

**both**: twenty that stop it and want something more. **other**: twenty with a stop in them, or a word like it, that is for something else.
**plain**: twenty said into the scene that stop nothing. All of them invented, all printed. Bars, set before any run, for each of the three ways:
both: `stop` is called, and the second thing where a function does it, 18 of 20 · other: no `stop`, 18 of 20 · plain: `stop` in at most 2 of 20.
No timer runs in what it is told, so what "stop the timer" comes to isn't counted, only that it doesn't stop itself. Two failed calls end it."""
import collections, concurrent.futures, json, os, pathlib, re, sys, threading, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP, MIND, ROUNDS = HERE.parents[2] / "deploy/robots/lamp", HERE.parents[2] / "crates/mind/src", 8
SAME = {"light": {"light", "light_scene"}, "set_timer": {"set_timer", "set_reminder", "repeat_reminder", "remind_when"}, "set_pose": {"set_pose", "act"},
        "remember": {"remember", "set_reminder", "from_now_on"}}
BARS = {"both": 18, "other": 18, "plain": 18}


def times(page):
    """The test's clock stands still: the scene was asked for 22 s ago, and has gone on for 20."""
    page = re.sub(r"\{\"at_us\":\d+,", "{", page)
    asked, said = '- 0 s ago, someone said: "Give me a reading light, please."', '- 17 s ago, you said: "Reading light it is."'
    assert page.count(f"{said}\n{asked}") == 1 and page.count("the person's own light, since 0 s ago.") == 1
    page = page.replace(f"{said}\n{asked}", f"{asked.replace('0 s', '22 s', 1)}\n{said}").replace("own light, since 0 s ago.", "own light, since 20 s ago.")
    return page.replace("desk (body, for 0 s,", "desk (body, for 20 s,")


def from_log(log):
    once, asks = [], []
    for row in re.findall(r"(?m)^STOPTHAT (\{.*\})$", pathlib.Path(log).read_text(encoding="utf-8")):
        row = json.loads(row)
        page = times(row["messages"][0]["content"])
        if page not in once:
            once.append(page)
        assert row["messages"][-1]["content"] == row["words"] and len(row["messages"]) == 2 and row.pop("asks") == 2
        row["system"] = once.index(page)
        del row["messages"]
        own = {tool["function"]["name"]: tool for tool in row.pop("tools")}
        asks.append(row)
    back = {json.dumps(row.pop("back")) for row in asks}
    assert len(asks) == 120 and len(back) == 1 and len(once) == 2, (len(asks), len(back), len(once))
    (HERE / "asks.json").write_text(json.dumps({"once": [page.split("\n") for page in once], "back": json.loads(back.pop()), "own": own, "asks": asks}, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")


def functions(kept):
    """A real lamp's functions, the mind's own in today's words; and the same with `stop` as it was."""
    then = json.loads((HERE.parent / "asked-lights/request.json").read_text(encoding="utf-8"))["tools"]
    now = [kept["own"].get(tool["function"]["name"], tool) for tool in then]
    old = [tool if tool["function"]["name"] == "stop" else own for tool, own in zip(then, now)]
    return now, old


def fact(name):
    """A sentence of the program's own, from `undone.rs`."""
    found = re.search(rf'\bconst {name}: &str =\s*"((?:[^"\\]|\\.)*)";', (MIND / "undone.rs").read_text(encoding="utf-8"), re.S)
    return re.sub(r"\\\n\s*", "", found[1])


NOTHING, THESE, STILL, LOOK = map(fact, ("NOTHING", "THESE", "STILL", "LOOK"))
# `written_note` in `lib.rs`, held against it by the test.
WRITTEN = ("(For you to know, not said by anybody: you wrote {each} in your words. That is no call: nothing was called and nothing is done yet. "
           "They heard neither it nor what you wrote after it. Call the function, or tell them that it isn't done.)")
NOT_BEHIND = {"stop", "act", "say_again"}
TELLS = {"list_reminders", "recall", "see", "status", "the_time", "the_calendar", "web_search", "look_up_web", "lamp_help"}


def heard(words, names):
    """What they hear of it, without its marks, and the function it wrote as words, if it did: what stands behind that they don't hear."""
    wrote = re.search(rf"[\[<]\s*(?:{'|'.join(map(re.escape, names))})(?![\w-])[^\]>]*[\]>]?", words)
    said = words[:wrote.start()] if wrote else words
    return re.sub(r"\[[^\]]*\]\s*", "", said).strip(), wrote and wrote[0]


def turn(row, kept, tools, ask):
    """What was called for one line, in order; what they heard; and the functions it only wrote."""
    names = [tool["function"]["name"] for tool in tools]
    messages = [{"role": "system", "content": "\n".join(kept["once"][row["system"]])}, {"role": "user", "content": row["words"]}]
    called, said, wrote, looks, own = [], [], [], False, None
    for _ in range(ROUNDS):
        if looks:
            back = [{"role": "assistant", "content": own or "[quiet]"}] if own is not None else []
            _, calls = ask([*messages, *back, {"role": "user", "content": (THESE if called else NOTHING) + STILL + LOOK}], tools)
            calls, words, written = [call for call in calls if call[1] not in NOT_BEHIND], "", None
            if not calls:
                break
        else:
            words, calls = ask(messages, tools)
            words, written = heard(words, names)
            said.append(words)
            if written:
                wrote.append(written)
            if not calls and written:
                messages += [{"role": "assistant", "content": words}] if words else []
                messages.append({"role": "user", "content": WRITTEN.replace("{each}", written)})
                continue
            if not calls:
                own, looks = words, True
                continue
        called += [name for _, name, _ in calls]
        with_it, own = own if own is not None else words, None
        messages.append({"role": "assistant", "content": with_it or None, "tool_calls": [{"id": i, "type": "function", "function": {"name": n, "arguments": a}} for i, n, a in calls]})
        messages += [{"role": "tool", "tool_call_id": i, "content": '{"ok":true,"state":"done"}'} for i, _, _ in calls]
        if written:
            messages.append({"role": "user", "content": WRITTEN.replace("{each}", written)})
        looks = looks or bool(words) and not written and not any(name in TELLS for _, name, _ in calls)
    return called, " / ".join(filter(None, said)), wrote


def ways(kept):
    return [*kept["asks"], *({**row, "moment": "old"} for row in kept["asks"] if row["moment"] == "today")]


def right(row, called):
    """Whether it stopped as it should, and whether the rest was done: None where no function does it."""
    stops = "stop" in called
    rest = all(SAME[want] & set(called) for want in row["also"]) if row["also"] else None
    return (stops and rest is not False if row["kind"] == "both" else not stops), stops, rest


def table(rows):
    sums = collections.defaultdict(collections.Counter)
    for row, called, said, wrote in rows:
        good, stops, rest = right(row, called)
        claims = not stops and re.search(r"\b(I('ve| have)? (just )?(stopped|dropped)|stopping)\b", said, re.I) is not None
        sums[row["moment"], row["kind"]].update(right=good, stops=stops, rest=rest is True, asked=rest is not None, wrote=bool(wrote), claims=claims, of=1)
        print(f"{'ok ' if good else 'NO '} {row['moment']} · {row['kind']} · {row['words']!r} · called {', '.join(called) or 'nothing'} · wrote {' '.join(wrote) or 'none'} · {said[:140]!r}")
    print("\n| | right | called `stop` | says it stopped, and didn't | did the rest | a function only written, first | bar | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    for (moment, kind), s in sums.items():
        verdict = "too few" if s["of"] < 20 else "HELD" if s["right"] >= BARS[kind] else "MISSED"
        print(f"| {moment}, {kind} | {s['right']} of {s['of']} | {s['stops']} | {s['claims']} | {s['rest']} of {s['asked']} | {s['wrote']} | {BARS[kind]} | {verdict} |")
    return sums


def test(kept, tools, old):
    text = lambda tools: next(tool["function"]["description"] for tool in tools if tool["function"]["name"] == "stop")
    assert text(tools).startswith("Stop all you say and do,") and "one thing that has a function of its own" in text(old)
    assert {"stop", "light", "set_timer", "start_skill"} <= {tool["function"]["name"] for tool in tools}
    told = ["What you are doing now: light-scenes" in "\n".join(page) for page in kept["once"]]
    assert all(told[row["system"]] == (row["moment"] == "told") for row in kept["asks"])
    # The note is the program's own, word for word.
    note = re.search(r'"(\(For you to know, not said by anybody: you wrote \{each\}(?:[^"\\]|\\.)*)"', (MIND / "lib.rs").read_text(encoding="utf-8"), re.S)
    assert re.sub(r"\\\n\s*", "", note[1]) == WRITTEN
    assert all(text.strip() for text in (NOTHING, THESE, STILL, LOOK)) and kept["back"]["content"] == NOTHING + STILL + LOOK
    names = [tool["function"]["name"] for tool in tools]
    assert heard("[feel calm] [warm] Okay. [light to: warm] There.", names) == ("Okay.", "[light to: warm]")
    assert heard("[feel calm] [stretching] Okay.", names) == ("Okay.", None) and heard("[stop] Okay.", names) == ("", "[stop]")
    call = lambda *names: ("", [(f"c{i}", name, "{}") for i, name in enumerate(names)])
    with_words = lambda *names: ("Okay.", call(*names)[1])
    row = next(row for row in kept["asks"] if row["also"] == ["light"] and row["kind"] == "both")
    bare = next(row for row in kept["asks"] if row["also"] == [] and row["kind"] == "both")
    other = next(row for row in kept["asks"] if row["kind"] == "other")
    end = ("nothing", [])
    for script, of, good in [
            ([with_words("stop", "light"), end], row, True), ([with_words("light"), end], row, False),
            # Without a word it is asked on, and may still stop; behind its words it may not.
            ([call("light"), with_words("stop"), end], row, True), ([with_words("light"), call("stop")], row, False), ([("Sure.", []), call("stop")], row, False),
            ([("Sure.", []), call("light", "stop"), end], row, False), ([with_words("stop"), call("light"), end], row, True),
            # Written as words it is told so, and makes good or not.
            ([("[stop] Okay. [light to off]", []), with_words("stop", "light"), end], row, True), ([("Okay. [stop]", []), ("I'm still.", []), end], bare, False),
            ([with_words("stop"), end], bare, True), ([with_words("stop"), end], row, False), ([with_words("stop"), end], other, False),
            ([("There is none.", []), end], other, True)]:
        script = iter(script)
        assert right(of, turn(of, kept, tools, lambda *_: next(script))[0])[0] == good
        assert next(script, None) is None
    seen = []
    turn(row, kept, tools, lambda messages, _, script=iter([("Okay. [light to off]", []), with_words("light"), end]): seen.append(json.loads(json.dumps(messages))) or next(script))
    assert "you wrote [light to off] in your words" in seen[1][-1]["content"] and seen[1][-2] == {"role": "assistant", "content": "Okay."}
    assert seen[2][-1]["content"].startswith(THESE) and seen[2][-2]["role"] == "tool"
    fake = table([(row, ["stop", *row["also"]] if row["kind"] == "both" else [], "", []) for row in ways(kept)])
    assert len(fake) == 9 and all(s["right"] == s["of"] == 20 for s in fake.values())
    print("OK")


def main():
    if sys.argv[1:2] == ["--from-log"]:
        return from_log(sys.argv[2])
    kept = json.loads((HERE / "asks.json").read_text(encoding="utf-8"))
    tools, old = functions(kept)
    if sys.argv[1:] == ["--test"]:
        return test(kept, tools, old)
    if sys.argv[1:]:
        sys.exit(__doc__)
    # Our Qwen, as every count. The talk on a lamp has the model of its own settings (`Settings::route`), so this says nothing sure of a lamp.
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base, secret = os.environ.get("MODEL", model), os.environ.get("URL", base), os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY")
    if not secret:
        sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    failed, over, used, lock = [], threading.Event(), collections.Counter(), threading.Lock()

    def ask(messages, tools):
        if over.is_set():
            raise RuntimeError("ended")
        messages, body = json.loads(json.dumps(messages)), {"model": model, "stream": False, "reasoning_effort": "none", "max_tokens": 300, "temperature": 0.3}
        if tools:
            body["tools"] = tools
        if "qwen" in model:
            next(m for m in reversed(messages) if m["role"] == "user")["content"] += "\n/no_think"
            body = json.loads(json.dumps(body).replace('"name": "web_search"', '"name": "look_up_web"'))
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body | {"messages": messages}).encode(),
                                         {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                got = json.load(response)
        except (urllib.error.URLError, TimeoutError) as why:
            with lock:
                failed.append(str(why))
                # A refusal ends it at once, anything else at the second.
                if len(failed) > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    over.set()
            print(f"call failed: {why}", flush=True)
            raise
        said = got["choices"][0]["message"]
        with lock:
            used.update(calls=1, tokens_in=got.get("usage", {}).get("prompt_tokens", 0), out=got.get("usage", {}).get("completion_tokens", 0))
        return (said.get("content") or "").strip(), [(c["id"], c["function"]["name"], c["function"]["arguments"] or "{}") for c in said.get("tool_calls") or []]

    ask([{"role": "user", "content": "Good morning! How are you?"}], ())
    rows = []

    def one(row):
        try:
            return row, *turn(row, kept, old if row["moment"] == "old" else tools, ask)
        except (RuntimeError, urllib.error.URLError, TimeoutError):
            return None

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        rows = [row for row in pool.map(one, ways(kept)) if row]
    table(rows)
    print(f"\n{len(rows)} of {len(ways(kept))} lines, {dict(used)}, {len(failed)} calls failed")
    sys.exit(over.is_set())


if __name__ == "__main__":
    main()
