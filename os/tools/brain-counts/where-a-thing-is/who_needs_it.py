#!/usr/bin/env python3
"""Where a thing is: asked of the model behind each thought that names one, some 70 times an hour. Only the head uses the answer, and only while it could go there. How often could it? (The PM on #13331, 8246635975, 31 December.)
From `pai-thought`'s journal (when each was asked) and the bus's `world/state` (how the lamp stood, who had it, what it attends to). No model is asked and nothing is written. It prints counts: no word, name or place.

    python3 -B -I who_needs_it.py --journal FILE [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...     journal: `journalctl -o short-unix` or short-iso-precise; FILE: the bus's; each packed or not
    python3 -B -I who_needs_it.py --test

*Lies*: the body says neither standing nor rising: `pai-body` looks at no thing then, nor once it's up at one named before. *Up within 5 s*: the same, but it stood up right behind, so it may have been wanted.
*Talks*: a talk is open or the lamp speaks: `pai-attention` hands on no thing then. *Free*: all else; whoever is called or heard at that moment has the head too, and isn't told apart here.
*Named anew*: the step that named the thing began to be told at most 3 s before. *The same one*: any other, asked anew as something is different at its place, the head has turned or nothing was found.
*At the last one's place*: named anew and then found within a tenth of the picture of where the thing before it lay: most likely one thing by two names. The head may have turned between, so it's no more than a sign.

**Bars, before any run,** in an hour with 30 asks and more: lying and talking together a third of all or more: asking only when the head could go is the first piece · named anew at the last one's place a third of the free ones or
more: a thing by two names is the second · neither: say what the rest is, and build none of the two."""
import argparse, base64, bisect, collections, datetime, gzip, json, lzma, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ASK = re.compile(r"pai-mind: an ask(?: was given up(?: at (\d+) ms)?[^:]*)?: where a thing is, ")
TIMES = re.compile(r"headers at (\d+) ms(?:, begun at (\d+) ms)?(?:, whole at (\d+) ms)?")
TOPIC, AT = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"'), re.compile(r'"at"\s*:\s*(\d+)')
STALE_MS, SOON_MS, ANEW_MS, NEAR = 5_000, 5_000, 3_000, 0.1
LIES, SOON, TALKS, FREE, UNKNOWN = "it lies", "it lies, but is up within 5 s", "talks with somebody", "free", "the world says too little"


def opened(name):
    with open(name, "rb") as file:
        head = file.read(6)
    how = gzip.open if head[:2] == b"\x1f\x8b" else lzma.open if head == b"\xfd7zXZ\0" else open
    return how(name, "rt", encoding="utf-8", errors="replace")


def asks(lines):
    """When each was asked, in ms: the journal has it as it ends, with how long it took."""
    for text in lines:
        found = ASK.search(text)
        if not found:
            continue
        head = text.split(" ", 1)[0]
        try:
            at = (float(head) if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp()) * 1_000
        except ValueError:
            continue
        times = TIMES.search(text)
        took = found[1] or times and (times[3] or times[2] or times[1]) or 0
        yield at - int(took)


def told(lines):
    """[(ms, how it is, the step that named what it attends to and whether that's a thing, its place)] of each `world/state`."""
    for text in lines:
        topic = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
        if not topic or topic[1] != "world/state":
            continue
        try:
            row = json.loads(text)
            body = row.get("b")
            if body is None:
                body = json.loads(base64.b64decode(row["payload_b64"]))
            at = row.get("at") or (row.get("header") or {}).get("at_unix_ms") or AT.search(text)[1]
        except (ValueError, KeyError, TypeError):
            continue
        yield state(int(at), body)


def state(at, body):
    lamp = body.get("self") or {}
    stand = (lamp.get("posture") or {}).get("stand")
    speaks = any(act.get("who") == "voice" and act.get("what") == "speaking" for act in lamp.get("doing") or ())
    how = UNKNOWN if stand is None else LIES if stand not in ("standing", "rising") else TALKS if body.get("conversation_open") or speaks else FREE
    what = ((body.get("signals") or {}).get("mind") or {}).get("attends") or {}
    where = what.get("at") or {}
    return at, how, (what.get("step"), what.get("to") == "thing"), (where["x"], where["y"]) if where else None


def count(asked, states, begin=0, end=float("inf")):
    states = sorted(states, key=lambda one: one[0])
    at = [one[0] for one in states]
    first, place = {}, {}
    order = []
    for ms, _, (step, thing), where in states:
        if thing and step:
            if step not in first:
                first[step] = ms
                order.append(step)
            if where:
                place.setdefault(step, [where, where])[1] = where
    before = dict(zip(order[1:], order))
    out = collections.Counter()
    for ms in sorted(asked):
        if not begin <= ms < end:
            continue
        # The thing is told right behind the ask, as the step's end begins both: the state just after it.
        n = bisect.bisect_right(at, ms) - 1
        if n < 0 or ms - at[n] > STALE_MS:
            out[UNKNOWN, "", False] += 1
            continue
        how = states[n][1]
        later = states[n + 1:bisect.bisect_right(at, ms + SOON_MS)]
        if how == LIES and any(one[1] in (TALKS, FREE) for one in later):
            how = SOON
        soon = [one for one in [states[n], *states[n + 1:bisect.bisect_right(at, ms + 1_500)]] if one[2][1]]
        step = soon[-1][2][0] if soon else None
        anew = step is not None and ms - first[step] <= ANEW_MS
        was, now = place.get(before.get(step)), place.get(step)
        same = anew and bool(was and now) and max(abs(a - b) for a, b in zip(was[1], now[0])) <= NEAR
        out[how, "named anew" if anew else "the same one" if step else "no thing told", same] += 1
    return out


def report(out):
    every = sum(out.values())
    print("| how it was as it was asked | asked | named anew | of those at the last one's place | the same one |\n|---|---:|---:|---:|---:|")
    for how in (LIES, SOON, TALKS, FREE, UNKNOWN):
        mine = {key[1:]: n for key, n in out.items() if key[0] == how}
        of = lambda what: sum(n for (kind, _), n in mine.items() if kind == what)  # noqa: E731
        print(f"| {how} | {sum(mine.values())} | {of('named anew')} | {mine.get(('named anew', True), 0)} | {of('the same one')} |")
    idle = sum(n for key, n in out.items() if key[0] in (LIES, TALKS))
    free = sum(n for key, n in out.items() if key[0] == FREE)
    twice = out[FREE, "named anew", True]
    first, second = every >= 30 and 3 * idle >= every, every >= 30 and free and 3 * twice >= free
    word = "too few: under 30 asks" if every < 30 else " · ".join(filter(None, ["ask only when the head could go: first" if first else "", "one thing by two names: second" if second else ""])) or "neither: what is the rest?"
    print(f"\n{every} asked, {idle} of them while the head couldn't go there, {every - idle} left without those · **{word}**")
    return word


def test():
    def world(ms, stand="standing", talk=False, step="s-1", at=(0.5, 0.5), speaks=False):
        return {"t": "world/state", "at": ms, "b": {"self": {"posture": stand and {"stand": stand}, "doing": [{"who": "voice", "what": "speaking"}] if speaks else []}, "conversation_open": talk,
                                                    "signals": {"mind": {"attends": {"step": step, "to": "thing", **({"at": dict(zip("xy", at))} if at else {})}}}}}
    line = "1767.500 lamp pai-thought[1]: pai-mind: an ask: where a thing is, told 9 bytes, functions 0, lines 0; 5 tokens; headers at 300 ms, begun at 400 ms, whole at 500 ms; by x"
    assert list(asks([line, "1768.000 pai-mind: an ask was given up at 1000 ms: where a thing is, told 9 bytes", "1769.0 pai-mind: an ask: whether a skill fits, told"])) == [1_767_000, 1_767_000]
    read = lambda rows: list(told(json.dumps(row) for row in rows))  # noqa: E731
    packed = {"header": {"at_unix_ms": 7}, "topic": "world/state", "payload_b64": base64.b64encode(json.dumps(world(0)["b"]).encode()).decode()}
    assert read([packed])[0][:2] == (7, FREE), read([packed])
    rows = [world(s * 1_000, "folded" if s < 100 else "standing", 200 <= s < 300, f"s-{s // 50}", (0.5, 0.5) if s < 350 else (0.9, 0.5), 300 <= s < 310) for s in range(400)]
    asked = [1_500, 20_000, 98_000, 150_500, 175_000, 220_000, 305_000, 350_400, 900_000]
    out = count(asked, read(rows))
    assert out[LIES, "named anew", False] == 1 and out[LIES, "the same one", False] == 1 and out[SOON, "the same one", False] == 1, out
    assert out[FREE, "named anew", True] == 1 and out[FREE, "named anew", False] == 1 and out[FREE, "the same one", False] == 1, out
    assert out[TALKS, "the same one", False] == 2 and out[UNKNOWN, "", False] == 1 and sum(out.values()) == 9, out
    assert "too few" in report(out) and count(asked, read(rows), 0, 10_000).total() == 1
    many = lambda **kinds: collections.Counter({key: n for key, n in kinds["of"].items()})  # noqa: E731
    assert report(many(of={(LIES, "named anew", False): 10, (FREE, "named anew", False): 20})) == "ask only when the head could go: first"
    assert report(many(of={(FREE, "named anew", True): 10, (FREE, "the same one", False): 20})) == "one thing by two names: second"
    assert "neither" in report(many(of={(FREE, "the same one", False): 40})) and read([world(1, None)])[0][1] == UNKNOWN
    print("test: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--journal", action="append", default=[])
    ask.add_argument("--day")
    ask.add_argument("--from", dest="begin", default="00:00")
    ask.add_argument("--to", dest="end")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("files", nargs="*")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not ask.files or not ask.journal:
        raise SystemExit("which journal, and which record?")
    at = lambda text: datetime.datetime.strptime(f"{ask.day} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000  # noqa: E731
    begin, end = (at(ask.begin), at(ask.end) if ask.end else float("inf")) if ask.day else (0, float("inf"))
    asked, states = [], []
    for name in ask.journal:
        with opened(name) as lines:
            asked += asks(lines)
    for name in ask.files:
        with opened(name) as lines:
            try:
                states += told(lines)
            except (EOFError, OSError) as why:
                print(f"a file breaks off: {type(why).__name__}", file=sys.stderr)
    report(count(asked, states, begin, end))


if __name__ == "__main__":
    main()
