#!/usr/bin/env python3
"""It was turned down as "others are talking". What else did the lamp know just then that a person in the room would go by?

    what_else.py --test
    what_else.py BUS.jsonl[.gz] [MORE …] [--from "2026-12-29 10:44"] [--to "2026-12-29 12:00"]     # no model, seconds; counts and our own codes, no word

"Is their talk over?" can't be told from the words and the clock alone (`talk_faded.py`: 9 of 50 talks that go on taken for over). The PM on #13122, 12:32: which fact would a person have that the lamp isn't told? Whether they're still
turned to each other, or somebody has gone back to work. This counts how often the lamp *has* such a fact at that moment, before anybody builds on it:

- `turned`   of who is in view: to the lamp, away from it, or the eyes can't tell; how many are in view, and whether the eyes saw one speaking within the silence
- `doing`    what somebody is seen doing now (`humans/doing_now`, `world/doing`), with how sure
- `activity` what the eyes call the room's (`room/activity`)
- `unread`   whether in that silence somebody spoke whom no reader understood (Reviewer 5, 12:49): a line without a word, by how sure the ears are of a person. "Nobody has said a word for 36 s" means no word that anybody could read
- `sounds`   the loudest classes of the ears in the silence, but for speech (`ears/classes`): keys, a chair, steps

Each for what was turned down after less than 10 s of silence, and after 10 s and more. **Set before the first run:** a fact is worth a question of its own if it's known in 8 of 10 of the second kind. Known in fewer, the lamp hasn't got what
a person has, and it's then for whoever owns the eyes and ears. A topic that isn't in the record is told as that."""
import argparse
import bisect
import collections
import datetime
import gzip
import json
import sys
import tempfile

import word_in
from word_in import of

TOPICS = ("act/request", "act/progress", "world/state", "humans/doing_now", "world/doing", "room/activity", "ears/classes", "hearing/line")
SPEECH = ("speech", "conversation", "narration", "babbling", "whisper", "silence", "inside", "voice", "talk")


def rows_of(paths):
    out = []
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                if not any(topic in line for topic in TOPICS):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic in TOPICS and at is not None and isinstance(body, dict):
                    out.append((at / 1000 if at > 1e14 else at, topic, body))
    return sorted(out, key=lambda one: one[0])


def heard(body):
    """The names of the classes the ears gave, the surest first, whatever shape they come in, but for speech."""
    found = []

    def walk(value):
        if isinstance(value, dict):
            name = next((value[key] for key in ("name", "class", "label") if isinstance(value.get(key), str)), None)
            score = next((value[key] for key in ("score", "p", "confidence") if isinstance(value.get(key), (int, float))), None)
            if name and score is not None:
                found.append((score, name))
            for inner in value.values():
                walk(inner)
        elif isinstance(value, list):
            for inner in value:
                walk(inner)
    walk(body)
    return [name for score, name in sorted(found, reverse=True) if score >= 0.3 and not any(word in name.lower() for word in SPEECH)][:1]


def count(paths, since=0, until=float("inf")):
    rows = rows_of(paths)
    by = {topic: [(ms, body) for ms, its, body in rows if its == topic] for topic in TOPICS}
    for topic in TOPICS:
        if not by[topic]:
            print(f"NOT IN THE RECORD: {topic}")
    clocks = {topic: [ms for ms, _ in its] for topic, its in by.items()}

    def last(topic, at, most):
        n = bisect.bisect_right(clocks[topic], at) - 1
        return by[topic][n][1] if n >= 0 and at - clocks[topic][n] <= most else None
    wishes = {body.get("id") for _, body in by["act/request"] if body.get("from") == "thought" and of(body, "action", "kind") == "talk"}
    seen, tally, of_kind = set(), collections.defaultdict(collections.Counter), collections.Counter()
    for at, body in by["act/progress"]:
        if body.get("id") not in wishes or body.get("why") != "others_are_talking" or body["id"] in seen or not since <= at < until:
            continue
        seen.add(body["id"])
        world = last("world/state", at, 5_000) or {}
        silence = of(world, "heard", "spoke_ms_ago")
        kind = "not known" if not isinstance(silence, (int, float)) else "under 10 s" if silence < 10_000 else "10 s and more"
        of_kind[kind] += 1
        people = [one for one in world.get("people") or [] if isinstance(one, dict)]
        in_view = world.get("people_in_view") or 0
        turned = sorted("can't tell" if one.get("turned") is None else f"turned {one['turned']}" for one in people[:in_view])
        tally["in view", kind][in_view] += 1
        tally["turned", kind][", ".join(turned) or "nobody in view"] += 1
        now = last("humans/doing_now", at, 10_000)
        tally["doing now", kind]["not known" if now is None else f"{now.get('doing')}{'' if (now.get('confidence') or 0) >= 0.6 else ', unsure'}"] += 1
        doing = last("world/doing", at, 60_000)
        tally["world/doing", kind]["not known" if doing is None else f"{doing.get('kind')}{'' if (doing.get('sure') or 0) >= 0.6 else ', unsure'}"] += 1
        tally["activity", kind][str(of(last("room/activity", at, 60_000) or {}, "state") or "not known")] += 1
        first, end = (bisect.bisect_left(clocks["ears/classes"], edge) for edge in (at - min(silence or 0, 30_000), at))
        begun, until = (bisect.bisect_left(clocks["hearing/line"], edge) for edge in (at - (silence or 0) + 500, at))
        wordless = [its for _, its in by["hearing/line"][begun:until] if its.get("final") and not its.get("words")]
        tally["unread", kind]["somebody spoke, unread" if any((its.get("person_sure") or 0) > 50 for its in wordless) else "speech to text failed" if any(its.get("words_unknown") for its in wordless) else
                              "a line of nobody's" if wordless else "no line at all"] += 1
        names = collections.Counter(name for _, its in by["ears/classes"][first:end] for name in heard(its))
        tally["sounds", kind][names.most_common(1)[0][0] if names else "nothing but the room"] += 1
    print(f"turned down as others are talking: {sum(of_kind.values())} · " + " · ".join(f"{kind} {many}" for kind, many in of_kind.items()))
    for what in ("unread", "in view", "turned", "doing now", "world/doing", "activity", "sounds"):
        for kind in ("under 10 s", "10 s and more"):
            if of_kind[kind]:
                print(f"{what:12} {kind:13} of {of_kind[kind]}: " + " · ".join(f"{name} {many}" for name, many in tally[what, kind].most_common(8)))
    return tally


def test():
    line = lambda ms, topic, body: json.dumps({"t": topic, "at": ms, "b": body}) + "\n"
    ask = lambda ms, name: line(ms, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": "x"}}) + line(ms + 900, "act/progress", {"id": name, "status": "stopped", "why": "others_are_talking"})
    text = (line(1_000, "world/state", {"people_in_view": 1, "people": [{"turned": "away"}], "heard": {"spoke_ms_ago": 30_000}}) + line(1_100, "humans/doing_now", {"doing": "typing", "confidence": 0.9})
            + line(1_200, "ears/classes", {"top": [{"name": "Speech", "score": 0.9}, {"name": "Computer keyboard", "score": 0.7}]}) + line(1_250, "hearing/line", {"final": True, "person_sure": 98}) + ask(1_300, "a") + line(60_000, "world/state", {"heard": {"spoke_ms_ago": 2_000}}) + ask(60_100, "b"))
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write(text)
        file.flush()
        tally = count([file.name])
    assert tally["turned", "10 s and more"] == {"turned away": 1} and tally["doing now", "10 s and more"] == {"typing": 1} and tally["sounds", "10 s and more"] == {"Computer keyboard": 1}
    assert tally["unread", "10 s and more"] == {"somebody spoke, unread": 1} and tally["unread", "under 10 s"] == {"no line at all": 1}, tally
    assert tally["turned", "under 10 s"] == {"nobody in view": 1} and tally["doing now", "under 10 s"] == {"not known": 1}
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("days", nargs="*")
    parser.add_argument("--from", dest="begin")
    parser.add_argument("--to")
    args = parser.parse_args()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=word_in.ZONE).timestamp() * 1000
    if args.test:
        test()
    elif not args.days:
        sys.exit("which day?")
    else:
        count(args.days, ms(args.begin) if args.begin else 0, ms(args.to) if args.to else float("inf"))
