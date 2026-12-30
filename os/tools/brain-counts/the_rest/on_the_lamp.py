#!/usr/bin/env python3
"""A story of the lamp's was cut by a line of the list: what did it say next, and how soon?

    python3 -B on_the_lamp.py FOLDER...      a played `rest-35.json`: `cases.jsonl`, and `bus.jsonl` or `lamp/<topic>.jsonl` in each, packed or not
    python3 -B on_the_lamp.py --test

Bars, Builder 4's on #13122 (8187732970), set before the mend was built:
  listens  9 of 10 hear it go on, half of them within 3 s of their last word
  again    9 of 10 hear once more what they had just heard
  none     4 of 4 hear nothing more of the story
  own      4 of 4 are answered before any more of the story, or no fewer than without the mend (8188629906)
Under one of them the mend comes out again.

  asked    4 of 4 that asked them something back wait, and the story comes back behind what they say (#13165 8189538747)
  turned   it stays away
  louder   the story goes on by itself, whatever the lamp asks about its voice
  comes, leaves, over (`rest-later-9.json`): each line behind its own question, how long until the lamp's next sound, and its words. Bars, Builder 4's and Builder 3's (#13196 8215181020, 8215310568), of those in which
           it asked them something back: comes, the story in its own words, once · leaves, none of the story · of leaves and over, no answer to the last two lines waits over 1 s for the asking, by `pai-mind`'s journal
Of these every word of the lamp's behind the second line stands there, to be read. One that asked nothing back proves nothing for the first two.

Whether it says the same again is counted: of the first twenty words behind the line, how many runs of four stood in what they had heard. Whether it goes on or says something else needs somebody
who reads it: for that the words stand there, the lamp's own and the list's, all made up. A case whose story wasn't cut, or never began, proves nothing and stands apart. A line that made it
pause and go on by itself, with no answer, is `went on by itself`: for whoever listens that's right too."""
import base64, collections, gzip, json, os, re, sys

RUN, FIRST, SAME = 4, 20, 0.3


def rows(folder, name):
    path = f"{folder}/{name}"
    if not os.path.exists(path) and not os.path.exists(path + ".gz"):
        return
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as file:
        for text in file:
            try:
                yield json.loads(text)
            except ValueError:
                return  # The last row of a list that still plays.


def told(folder, topic):
    own = f"lamp/{topic.replace('/', '_')}.jsonl"
    alone = any(os.path.exists(f"{folder}/{own}{end}") for end in ("", ".gz"))
    for one in rows(folder, own if alone else "bus.jsonl"):
        if "payload_b64" in one:
            if alone or one["header"].get("topic") == topic:
                yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
        elif one.get("t") == topic:
            yield one["at"], one["b"]


def plain(text):
    return re.findall(r"[a-z0-9']+", text.lower())


def same_again(before, after):
    """The share of runs of four in the first words of `after` that stood in `before`."""
    runs = lambda words: [tuple(words[at:at + RUN]) for at in range(len(words) - RUN + 1)]
    first, had = runs(plain(after)[:FIRST]), set(runs(plain(before)))
    return sum(run in had for run in first) / len(first) if first else 0.0


def from_its_sentence(before, after):
    """It takes up the sentence it was cut in, from its beginning (Reviewer 4's `495fc67a49`, #13165): that is going on, and not once more."""
    broken = plain(re.split(r"[.!?]\s", before)[-1])[:RUN]
    return bool(broken) and not re.search(r"[.!?]\s*$", before) and plain(after)[:len(broken)] == broken


def heard(text, characters):
    """The words up to as many characters as the voice says were heard, spaces left out."""
    if characters is None:
        return text
    at = 0
    for place, letter in enumerate(text):
        at += not letter.isspace()
        if at >= characters:
            return text[:place + 1]
    return text


def look(folder):
    says, acts = collections.defaultdict(dict), collections.defaultdict(dict)
    for _, body in told(folder, "voice/saying"):
        says[body["of"]][body["at"]] = body["words"]
    for at, body in told(folder, "act/progress"):
        if body.get("kind") == "speech":
            acts[body["id"]].setdefault("began" if body["status"] == "started" else "over", (at, body))
    text = lambda of: "".join(words for _, words in sorted(says[of].items()))
    spoken = sorted((one["began"][0], of, one.get("over")) for of, one in acts.items() if "began" in one)
    cases = [case for case in rows(folder, "cases.jsonl") if len(case.get("said", [])) > 1]
    out = []
    for n, case in enumerate(cases):
        line, ends = case["said"][1], cases[n + 1]["said"][0]["from"] if n + 1 < len(cases) else float("inf")
        story = [one for one in spoken if one[0] < line["from"]][-1:]
        kind = case["id"].split("-")[1]
        if not story or story[0][0] < case["said"][0]["from"] or story[0][2] and story[0][2][0] < line["from"]:
            out.append((case["id"], kind, None, "no story under way: proves nothing", 0, ""))
            continue
        _, of, over = story[0]
        if kind in ("comes", "leaves", "over"):
            turns = []
            for at, asked in enumerate(case["said"][1:], 1):
                until = case["said"][at + 1]["from"] if at + 1 < len(case["said"]) else ends
                its = [(began, one) for began, one, _ in spoken if asked["from"] < began < until]
                turns.append((f"{(its[0][0] - asked['to']) / 1000:.1f} s: " if its else "nothing") + " ".join(text(one).strip() for _, one in its)[:300])
            out.append((case["id"], kind, None, "read it" if "?" in turns[0] else "it asked nothing back: proves nothing", 0, " || ".join(turns)))
            continue
        if kind in ("asked", "turned", "louder"):
            third = case["said"][2]["from"] if len(case["said"]) > 2 else ends
            between = " ".join(text(one).strip() for at, one, _ in spoken if line["from"] < at < third)
            behind = " ".join(text(one).strip() for at, one, _ in spoken if third < at < ends)
            asks = "?" in between
            out.append((case["id"], kind, None, "read it" if asks or kind == "louder" else "it asked nothing back: proves nothing", 0, f"{between[:300]} || {behind[:300]}"))
            continue
        next_ = next(((at, of) for at, of, _ in spoken if line["from"] < at < ends), None)
        if next_ is None:
            whole = over and over[1]["status"] == "done"
            out.append((case["id"], kind, 0.0 if whole else None, "went on by itself" if whole else "nothing more", 0, ""))
            continue
        had = heard(text(of), over and over[1].get("heard"))
        again = same_again(had, text(next_[1]))
        out.append((case["id"], kind, (next_[0] - line["to"]) / 1000, "goes on from the beginning of its sentence" if kind != "again" and from_its_sentence(had, text(next_[1])) else "the same again" if again >= SAME else "goes on or says something else: read it", again, f"…{' '.join(had.split()[-10:])} || {' '.join(text(next_[1]).split()[:24])}"))
    return out


def main(folders):
    every = [one for folder in folders for one in look(folder)]
    for id_, _, took, what, again, words in every:
        print(f"{id_} | {'-' if took is None else f'{took:.1f} s'} | {what} | {again:.2f} | {words}")
    print()
    for kind in ("listens", "again", "own", "none", "asked", "turned", "louder", "comes", "leaves", "over"):
        some = [one for one in every if one[1] == kind and "proves nothing" not in one[3]]
        what = collections.Counter(one[3].split(":")[0] for one in some)
        print(f"{kind}: {len(some)} that prove something; {dict(what)}; within 3 s of their last word: {sum(one[2] is not None and one[2] <= 3 for one in some)}")


def test():
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        put = lambda name, some: open(f"{folder}/{name}", "w").write("\n".join(json.dumps(one) for one in some))
        case = lambda kind, t: {"id": f"rest-{kind}-01", "said": [{"from": t, "to": t + 2_000}, {"from": t + 10_000, "to": t + 11_000}]}
        put("cases.jsonl", [case("listens", 0), case("again", 60_000), case("none", 120_000), case("listens", 180_000), case("again", 240_000)])
        say = lambda at, of, words: {"t": "voice/saying", "at": at, "b": {"of": of, "at": 0, "words": words}}
        act = lambda at, of, status, **more: {"t": "act/progress", "at": at, "b": {"id": of, "kind": "speech", "status": status, **more}}
        story = "Once there was a keeper who lit the lamp each night and sang to the sea. "
        put("bus.jsonl", [
            say(3_000, "s1", story), act(3_000, "s1", "started"), act(10_200, "s1", "stopped", heard=30), say(13_000, "a1", "And one night a small boat came by without a light."), act(13_000, "a1", "started"),
            say(63_000, "s2", story), act(63_000, "s2", "started"), act(70_200, "s2", "stopped"), say(75_000, "a2", "I said: who lit the lamp each night and sang to the sea."), act(75_000, "a2", "started"),
            say(123_000, "s3", story), act(123_000, "s3", "started"), act(130_200, "s3", "stopped"),
            say(183_000, "s4", story), act(183_000, "s4", "started"), act(199_000, "s4", "done")])
        told_ = look(folder)
        put("cases.jsonl", [{"id": "rest-asked-01", "said": [{"from": 0, "to": 2_000}, {"from": 10_000, "to": 11_000}, {"from": 20_000, "to": 21_000}]}])
        put("bus.jsonl", [say(3_000, "s1", story), act(3_000, "s1", "started"), act(10_200, "s1", "stopped"), say(13_000, "a1", "What should we call him?"), act(13_000, "a1", "started"), act(15_000, "a1", "done"),
                          say(23_000, "a2", "Tom it is. And one night a boat came."), act(23_000, "a2", "started")])
        one, = look(folder)
        put("cases.jsonl", [{"id": "rest-comes-01", "said": [{"from": 0, "to": 2_000}, {"from": 10_000, "to": 11_000}, {"from": 20_000, "to": 21_000}, {"from": 30_000, "to": 31_000}]}])
        put("bus.jsonl", [say(3_000, "s1", story), act(3_000, "s1", "started"), act(10_200, "s1", "stopped"), say(13_000, "a1", "What should we call him?"), act(13_000, "a1", "started"), act(15_000, "a1", "done"),
                          say(33_500, "a2", "And one night a boat came."), act(33_500, "a2", "started")])
        back, = look(folder)
        assert back[3:] == ("read it", 0, "2.0 s: What should we call him? || nothing || 2.5 s: And one night a boat came."), back
    assert [(one[2], one[3].split(":")[0]) for one in told_] == [(2.0, "goes on or says something else"), (4.0, "the same again"), (None, "nothing more"), (0.0, "went on by itself"), (None, "no story under way")], told_
    assert one[3:] == ("read it", 0, "What should we call him? || Tom it is. And one night a boat came."), one
    assert from_its_sentence("It was dark. The lamp turned, and the", "The lamp turned, and the beam went round.")
    assert not from_its_sentence("It was dark. The lamp turned.", "The lamp turned.") and not from_its_sentence("It was dark. The lamp turned, and", "Then it slept.")
    assert heard("Ab cd ef", 3) == "Ab c"
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
