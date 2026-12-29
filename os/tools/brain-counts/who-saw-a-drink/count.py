#!/usr/bin/env python3
"""Somebody drinks or eats in front of the lamp: who on the lamp notices? Three look, and none knows of the others. From a day's record; no model is asked, nothing is
written, and no word, name or time of anybody is printed: counts alone.

    count.py RECORD --from "2026-12-29 08:55" --to "2026-12-29 18:17" BUS...     # RECORD: the folder with `day.*.jsonl`; BUS: `bus.jsonl` or `pai-bus record`, packed or plain
    count.py --test

- **`pai-seen`** (`humans/doing_seen`): eight pictures in 8.4 s, once a minute, to our action model. This is the one the lamp goes by.
- **its own eyes** (`humans/doing_now`): one picture each five seconds, read on the lamp, the last four together. Nobody goes by a drink of theirs.
- **its thinking**, what it writes down of a picture with nobody asking for it. It names a thing in a hand as well: only a mouth that drinks or eats counts here, by its words.

Nobody wrote down who drank when, so none of the three is the truth. The thinking is held to be the witness, as it reads whole pictures in words and is asked by neither of the
others: how often does each of the two say the same within half a minute of it? And of what the eyes say, how often does it say so too, if it looked then at all?
What one says within a minute of the last time is the same drink. It may have been told by its page that they drank: that makes it agree with `pai-seen` oftener, never with the eyes.

Sum, before any run: a sip of four seconds falls into 8.4 of 60 s one time in five; our model knew 22 of 48 drinks (Arena, 29 Dec): one sip in ten.

**Bars, before any run,** for `pai-seen` going by the eyes' own reading too, and by it alone where it hasn't looked. Fewer than ten say nothing.
- of the thinking's drinks and meals the eyes have 3 in 5, and at least twice as many as `pai-seen`
- of the eyes' own, where the thinking looked within half a minute, it says so too in 4 of 5: a drink that wasn't one keeps a hint back that was wanted
"""
import base64
import collections
import datetime
import gzip
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

SEEN, NOW = "humans/doing_seen", "humans/doing_now"
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
NEAR, SAME = 30_000, 60_000
MOUTH = r"(?:mouth|lips|face)"
ACTS = {
    "drinking": re.compile(rf"\b(?:drinks|drinking|sips|sipping|takes? a (?:sip|drink)|taking a (?:sip|drink)|(?:cup|mug|glass|bottle|can|straw)\b[^.;,\n]{{0,30}}\b(?:to|at|against)\b[^.;,\n]{{0,12}}\b{MOUTH})\b", re.I),
    "eating": re.compile(rf"\b(?:eats|eating|chews|chewing|bites|biting|takes? a bite|taking a bite|(?:food|spoon|fork|chopsticks|sandwich|snack|fruit)\b[^.;,\n]{{0,30}}\b(?:to|at|in)\b[^.;,\n]{{0,12}}\b{MOUTH})\b", re.I),
}
NOT = re.compile(r"\b(?:no one|nobody|not|isn't|aren't|without|stopped|finished|no longer|or)\b[^.;\n]{0,25}$", re.I)
SEES = re.compile(r"^(?:seeing|(?:the )?people)\s*:", re.I)


def by_words(text):
    """What it wrote that somebody does with their mouth. By its two lines of what it sees: not what it hears, thinks or has learned, nor what isn't so."""
    seen = set()
    for line in text.split("actions:")[0].splitlines():
        if not SEES.match(line.strip()):
            continue
        for what, words in ACTS.items():
            if any(not NOT.search(line[:found.start()]) for found in words.finditer(line)):
                seen.add(what)
    return seen


def bus(names):
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
            try:
                for text in lines:
                    found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                    if not found or found[1] not in (SEEN, NOW):
                        continue
                    try:
                        one = json.loads(text)
                        if "payload_b64" in one:
                            yield one["header"]["at_unix_ms"], found[1], json.loads(base64.b64decode(one["payload_b64"]))
                        elif "b" in one:
                            yield one["at"], one["t"], one["b"]
                    except (ValueError, KeyError):
                        continue
            except EOFError:        # one still being written
                pass


def thoughts(folder, since, until):
    asked = {}
    for row in with_me.rows(folder):
        if row.get("by") != "stream":
            continue
        if row.get("what") == "asked":
            asked[row.get("id")] = row["at_ms"], bool((row.get("facts") or {}).get("pictures", True))
        elif row.get("what") == "answered" and row.get("id") in asked:
            at, seeing = asked.pop(row["id"])
            if seeing and since <= at < until:
                yield at, by_words(with_me.of(row, "words", "text") or "")


def episodes(times):
    kept = []
    for at in sorted(times):
        if not kept or at - kept[-1][1] > SAME:
            kept.append([at, at])
        kept[-1][1] = at
    return kept


def close(one, others):
    return any(first - NEAR <= one[1] and one[0] <= last + NEAR for first, last in others)


def count(looks, said):
    """`looks`: (ms, what its thinking saw); `said`: (ms, topic, body)."""
    out = {}
    for what in ACTS:
        thinking = episodes(at for at, had in looks if what in had)
        eyes = episodes(at for at, topic, body in said if topic == NOW and body.get("doing") == what)
        seen = episodes(at for at, topic, body in said if topic == SEEN and body.get("what") == what)
        looked = [one for one in eyes if any(one[0] - NEAR <= at <= one[1] + NEAR for at, _ in looks)]
        out[what] = {"its thinking": len(thinking), "its eyes": len(eyes), "`pai-seen`": len(seen), "thinking, and the eyes too": sum(close(one, eyes) for one in thinking),
                     "thinking, and `pai-seen` too": sum(close(one, seen) for one in thinking), "eyes, where the thinking looked": len(looked), "of these it says so too": sum(close(one, thinking) for one in looked),
                     "`pai-seen`, and either of the others": sum(close(one, thinking + eyes) for one in seen)}
    return out


def show(out, looks, said):
    topics = collections.Counter(topic for _, topic, _ in said)
    print(f"{len(looks)} thoughts with a picture, {topics[NOW]} readings of its eyes, {topics[SEEN]} words of `pai-seen`" + ("" if topics[NOW] else ". **Its eyes said nothing: not recorded, or no yes of the owner's**") + "\n")
    print("| | " + " | ".join(out) + " |\n|---|" + "---:|" * len(out))
    for row in next(iter(out.values())):
        print(f"| {row} | " + " | ".join(str(one[row]) for one in out.values()) + " |")
    add = lambda row: sum(one[row] for one in out.values())  # noqa: E731
    word = lambda n, ok: "too few to say" if n < 10 else "held" if ok else "**missed**"  # noqa: E731
    of, eyes, seen = add("its thinking"), add("thinking, and the eyes too"), add("thinking, and `pai-seen` too")
    looked, too = add("eyes, where the thinking looked"), add("of these it says so too")
    print(f"\n- of the thinking's the eyes have 3 in 5, and twice as many as `pai-seen`: {eyes} and {seen} of {of}, {word(of, eyes * 5 >= of * 3 and eyes >= 2 * seen)}")
    print(f"- of the eyes' it says so too in 4 of 5: {too} of {looked}, {word(looked, too * 5 >= looked * 4)}")


def test():
    for text, want in (("the people: one, drinking from a mug.", {"drinking"}), ("seeing: a cup in their hand\nthe people: one, typing", set()), ("seeing: he lifts the mug to his lips", {"drinking"}), ("the people: one, not eating", set()),
                       ("thought: I wonder what they are drinking", set()), ("the people: two, one eating noodles, one sipping tea", {"eating", "drinking"}), ("seeing: a desk\nactions:\n- say: are you drinking?", set()),
                       ("the people: one, has finished eating", set()), ("seeing: a bottle at the edge of the desk", set()), ("listening: she asks what you are drinking\nlearning: they like eating late", set())):
        assert by_words(text) == want, (text, by_words(text))
    s = 1000
    looks = [(at * s, {"drinking"} if at in (100, 104, 500) else set()) for at in range(0, 1000, 4)]
    said = [(98 * s, NOW, {"doing": "drinking"}), (103 * s, NOW, {"doing": "drinking"}), (300 * s, NOW, {"doing": "drinking"}), (505 * s, SEEN, {"what": "drinking"}), (700 * s, NOW, {"doing": "working"})]
    out = count(looks, said)
    assert list(out["drinking"].values()) == [2, 2, 1, 1, 1, 2, 1, 1], out
    assert count([], said)["drinking"]["eyes, where the thinking looked"] == 0
    show(out, looks, said)
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    given = sys.argv[1:]
    since, until = (datetime.datetime.strptime(given[given.index(name) + 1], "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for name in ("--from", "--to"))
    files = [one for n, one in enumerate(given) if not one.startswith("--") and given[n - 1] not in ("--from", "--to")]
    looks = list(thoughts(files[0], since, until))
    said = [one for one in bus(files[1:]) if since <= one[0] < until]
    show(count(looks, said), looks, said)


if __name__ == "__main__":
    main()
