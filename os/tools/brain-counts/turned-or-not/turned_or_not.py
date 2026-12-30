#!/usr/bin/env python3
"""Does it take a line for its own because the one who spoke was turned to it? The judge's own question (`crates/mind/src/for_me_yours.md`, told as `for_me.rs` tells it), about
real lines of a day with people, each asked twice: "wasn't looking at you" and "was facing you before they spoke too". Nothing else differs.

    URL=… KEY=… MODEL=… python3 -B turned_or_not.py --from 10:07 --to 18:17 [--day YYYY-MM-DD] BUS_FILE...      2 calls a line, two at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    … --as-before   instead, "is turned away from you" and then "wasn't looking at you". The first was told until 30 Dec 2026, also of whoever faced the lamp and read their screen
                    (hear-m2, #13270). Bar: of the 40 for others at most 2 are the lamp's by today's words that weren't by those; the other 20 have none
    … --check       no model is asked: how many lines there are, and in how many of the day it is told at all which way they were turned
    python3 -B turned_or_not.py --test

Lines with somebody in view, evenly over the day: 40 the judge gave to somebody else, and up to 20 it took for its own with no name in them. Prints numbers alone: no word, name or time.
**Bars, before any call** (Reviewer 5, #13038 8150456461): of the 40 that were for others, "was facing you" makes at most 2 the lamp's that "wasn't looking" doesn't. The other 20
have no bar: they show whether the sentence helps at all. Left out of the question: what its name sounded like, a stop, noise."""
import argparse, base64, collections, concurrent.futures, datetime, gzip, json, os, pathlib, re, sys, urllib.error, urllib.request  # noqa: E401

OS = pathlib.Path(__file__).resolve().parents[3]
ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE, VERDICT, WORLD = "hearing/line", "call/verdict", "world/state"
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
AWAY, FACING = "The one who spoke wasn't looking at you.\n", "The one who spoke was facing you before they spoke too.\n"
BEFORE = "The one who spoke is turned away from you.\n"
MOST = {"others": 40, "its own": 20}
IN_VIEW = {1: "In view: one person.\n", 2: "In view: two people.\n"}


def messages(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if found and found[1] in (LINE, VERDICT, WORLD):
                    yield found[1], text
        except EOFError:        # one still being written
            pass


def opened(text):
    one = json.loads(text)
    if "payload_b64" in one:
        return one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
    return one["at"], one["b"]


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def told(line, world, turned):
    """As `told` in `for_me.rs` has it, for a line with nothing beside its words."""
    names, over = {}, line["start_us"] + (line.get("sound") or {}).get("for_ms", 0) * 1000

    def who(face):
        track = next((one["track"] for one in world.get("people") or [] if face and face in (one.get("ids") or [])), face)
        return "somebody" if not track else names.setdefault(track, "voice " + chr(65 + len(names) % 26))
    faces = len(((((world.get("signals") or {}).get("faces") or {}).get("it") or {}).get("faces")) or world.get("people") or [])
    text = (IN_VIEW.get(faces) or f"In view: {faces} people.\n") + turned + "Said before, oldest first:\n"
    before = []
    for one in (world.get("happened") or {}).get("entries") or []:
        if one["at_us"] <= over and one.get("ref") != line["line"]:
            heard, said = one.get("heard") or {}, one.get("said") or {}
            if heard.get("words"):
                before.append((one["at_us"], who(heard.get("face")), heard["words"]))
            elif said.get("text"):
                before.append((one["at_us"], "you", said["text"]))
    for at, name, words in sorted(before, key=lambda one: one[0]):
        text += f"- {(over - at) // 1_000_000} s ago, {name} said: {quoted(words)}\n"
    return text + ("" if before else "- nothing\n") + f"Just now, {who(line.get('face'))} said: {quoted(line['words'])}"


def cases(names, since, until):
    lines, world, got, faced = {}, None, {"others": [], "its own": []}, collections.Counter()
    for name in names:
        for topic, text in messages(name):
            if topic == WORLD:
                world = text
                continue
            at, body = opened(text)
            if not since <= at <= until:
                continue
            if topic == LINE:
                if body.get("final") and body.get("words"):
                    lines[body["line"]] = body
                continue
            line = lines.get(body["line"])
            if not body.get("settled", True) or not line or line.get("care") or world is None:
                continue
            lines.pop(body["line"])
            called = body.get("called") or {}
            kind = "its own" if called.get("open") and called.get("why") == "for_me" else "others" if not called.get("open") and body.get("said_to") in ("person", "phone") else None
            if not kind:
                continue
            now = opened(world)[1]
            heard = next((one.get("heard") or {} for one in (now.get("happened") or {}).get("entries") or [] if one.get("ref") == body["line"]), {})
            face = heard.get("face") or line.get("face")
            faced[kind, bool(face)] += 1
            if now.get("people"):
                got[kind].append(({**line, "face": face}, now))
    return got, faced


def evenly(those, most):
    return those if len(those) <= most else [those[n * len(those) // most] for n in range(most)]


def ask(base, secret, model, question, text):
    body = {"model": model, "stream": False, "reasoning_effort": "low", "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    for last in (False, True):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                said = json.load(response)["choices"][0]["message"].get("content") or ""
            word = re.search(r"[a-z]+", re.sub(r"(?s)<think>.*?</think>", "", said).lower())
            return word[0] if word else ""
        except (urllib.error.URLError, TimeoutError, KeyError, ValueError):
            if last:
                return None


def test():
    world = {"people": [{"track": "f1", "ids": ["f1", "f4"]}], "happened": {"entries": [
        {"at_us": 1_000_000, "ref": "l-0", "heard": {"words": "Pass me the \"red\" pen", "face": "f4"}}, {"at_us": 3_000_000, "ref": "d-1", "said": {"text": "It's a nice pen."}},
        {"at_us": 9_000_000, "ref": "l-1", "heard": {"words": "Thanks", "face": "f1"}}]}}
    line = {"line": "l-1", "words": "Thanks", "face": "f1", "start_us": 8_000_000, "sound": {"for_ms": 1000}}
    text = told(line, world, FACING)
    assert text == ("In view: one person.\n" + FACING + "Said before, oldest first:\n- 8 s ago, voice A said: \"Pass me the 'red' pen\"\n- 6 s ago, you said: \"It's a nice pen.\"\n"
                    'Just now, voice A said: "Thanks"'), text
    mind = (OS / "crates/mind/src/for_me.rs").read_text(encoding="utf-8")
    for words in (AWAY, FACING, IN_VIEW[1], IN_VIEW[2], "Said before, oldest first:\n", "- nothing\n"):
        assert json.dumps(words, ensure_ascii=False)[1:-1] in mind, words
    assert [evenly(list(range(9)), 3), evenly([1], 3)] == [[0, 3, 6], [1]]
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--test", action="store_true")
    given.add_argument("--check", action="store_true")
    given.add_argument("--as-before", action="store_true")
    given.add_argument("--from", dest="since")
    given.add_argument("--to", dest="until", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("files", nargs="*")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.files or not given.since:
        sys.exit("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000 for clock in (given.since, given.until))
    got, faced = cases(given.files, since, until)
    for kind, name in (("others", "for others"), ("its own", "its own, with no name")):
        known, of = faced[kind, True], faced[kind, True] + faced[kind, False]
        print(f"{name}: {of} lines, {len(got[kind])} with somebody in view; whose face said it was known of {known}, and only then is it told which way they were turned", flush=True)
    if given.check:
        return None
    question = (OS / "crates/mind/src/for_me_yours.md").read_text(encoding="utf-8").strip()
    row = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", row[1]), os.environ.get("URL", row[2])
    secret = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY")
    if not secret:
        sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    first, second = (BEFORE, AWAY) if given.as_before else (AWAY, FACING)
    names = ("told as turned away", "told as not looking") if given.as_before else ("not looking", "facing")
    for kind, most in MOST.items():
        those = evenly(got[kind], most)
        texts = [told(line, world, turned) for line, world in those for turned in (first, second)]
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            words = list(pool.map(lambda text: ask(base, secret, model, question, text), texts))
        pairs = [(away == "lamp", facing == "lamp") for away, facing in zip(words[::2], words[1::2]) if away is not None and facing is not None]
        made, lost = sum(b and not a for a, b in pairs), sum(a and not b for a, b in pairs)
        bar = f" · bar at most 2: {'held' if made <= 2 else '**missed**'}" if kind == "others" else ""
        print(f"{kind}: {len(pairs)} of {len(those)} answered both times. The lamp's when {names[0]} {sum(a for a, _ in pairs)}, when {names[1]} {sum(b for _, b in pairs)}; "
              f"made its own by the second {made}, lost by it {lost}{bar}", flush=True)
    return None


if __name__ == "__main__":
    sys.exit(main())
