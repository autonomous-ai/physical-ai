#!/usr/bin/env python3
"""who_broke_in.py [--second NUMBER ...] FOLDER... : whose were the lines that opened over the lamp's own answer, and that nobody was played for? `who_broke_in.py --test`

FOLDER is a played list with bus.jsonl[.gz] and cases.jsonl[.gz]. A line counts as in `whole_by_length.py` (Reviewer 1): its first `hearing/turn` came while an answer sounded, and not within a
played line or 1.5 s behind one. NUMBER is the voice's number of a lamp or an assistant known to have stood in the room. No model, no sound; it prints times, counts and codes, never a word.

The names, in this order, set down before it saw a list:
  the second lamp      its voice has one of the NUMBERs, or one of its lines that has one begins within TALK_S of it
  the lamp itself      two words and more, all of them in what it was just saying, in their order; or of four and more at least three quarters
  perhaps the lamp     one word, and it stands there: that can be chance
  one of our voices    its voice has the number a played line got
  somebody             two words and more, and not half of them the lamp's: a person, or that other lamp with no number told
  a noise: KIND        no word, and the sharpest kind the ears heard there is none of a voice, NOISE or more sure
  can't tell           all else
The played lists don't keep `voice/saying`. Then what the lamp said is taken from `voice/line`, told once an answer is over: of its words those that stand as far into it as the line came into its
sound, from ROUND_S before to ROUND_S behind. Where neither is there, or an answer has none, no line with words gets the name "the lamp itself", "perhaps" or "somebody": NOT TO BE TOLD.
And of the lines without a word: how often they open in which second of an answer, for each minute the lamp spoke in just that second. A room's noises come as often in each; what comes of the lamp's
own voice comes where the canceller has only begun, if it comes of that at all. With no cases.jsonl, as for a day, no line counts as played.
What it was just saying: the pieces of its words (`voice/saying`) that sounded from BACK_MS before the line to its end. Against the whole of a long answer two small words stand there by chance.
Beside each: how sure the ears were of a person, how loud it was over the room, how far the room's level rose as it began against the second before (dB), and the ears' word on whether that was the
lamp's own. For comparison the same of the played lines that began over the lamp's voice: those surely are somebody. Where a topic isn't in the record it says so."""
import collections, datetime, gzip, json, os, statistics, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from own_words import stands_in, words

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TALK_S, NOISE, BACK_MS, ROUND_S = 10, 0.3, 2_000, 4
SECONDS = ((0, 1), (1, 2), (2, 3), (3, 5), (5, 10), (10, 20), (20, 1 << 30))
VOICES = ("speech", "voice", "talk", "conversation", "narration", "babbl", "whisper", "sing", "laugh", "shout", "yell", "male", "child", "television", "radio", "music", "vocal")


def lines_of(folder, name):
    # A whole day is one file, and has the bus alone.
    path = folder if os.path.isfile(folder) else os.path.join(folder, name)
    with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as rows:
        for row in rows:
            if row.strip():
                yield json.loads(row)


def middle(values):
    values = [one for one in values if one is not None]
    return f"{statistics.median(values):.0f} ({len(values)})" if values else "none"


def rise(levels, at):
    """How far the level rose in the 300 ms from `at` on, against the loudest of the second before."""
    before = [db for t, db, _ in levels if at - 1_100 <= t < at - 100]
    since = [db for t, db, _ in levels if at - 100 <= t <= at + 300]
    return max(since) - max(before) if before and since else None


def just_said(pieces, rows, at, ms):
    """The words that sounded then. A piece goes from its own first sample to that of the next."""
    begins = sorted(pieces)
    when = [next((t for t, _, to, _ in rows if to > begin), float("inf")) for begin in begins]
    return words(" ".join(pieces[begin] for n, begin in enumerate(begins) if when[n] <= at + ms and (n + 1 == len(begins) or when[n + 1] >= at - BACK_MS)))


def about_then(text, rows, at):
    """The words of a whole answer that stand about as far into it as `at` into its sound. It stood still between two pieces: that time isn't counted."""
    sounding = [t for t, level, *_ in rows if level > 0]
    if not sounding or not text:
        return []
    all_, step = words(text), 0.0
    into = total = 0.0
    for before, now in zip(sounding, sounding[1:]):
        step = min(now - before, 300) / 1000
        total += step
        into += step if now <= at else 0
    return all_[max(0, int(len(all_) * (into - ROUND_S) / max(total, 0.1))):int(len(all_) * (into + ROUND_S) / max(total, 0.1)) + 1]


def its_own(n, own):
    return n >= 2 and (own == n or n >= 4 and own * 4 >= n * 3)


def read(folder, second):
    listed = any(os.path.exists(os.path.join(folder, name)) for name in ("cases.jsonl", "cases.jsonl.gz"))
    said, cases_ = [], list(lines_of(folder, "cases.jsonl")) if listed else []
    for case in cases_:
        said += [(one["from"], one["to"], case.get("id")) for one in case.get("said") or [] if one.get("from") and one.get("to")]
    answers, turns, heard, saying, levels, kinds, seen = collections.defaultdict(list), {}, {}, collections.defaultdict(dict), [], [], collections.Counter()
    texts, spoke, opened = [], collections.Counter(), collections.Counter()
    for row in lines_of(folder, "bus.jsonl"):
        topic, at, body = row["t"], row["at"], row["b"]
        if not isinstance(body, dict):
            continue
        seen[topic] += 1
        if topic == "speaker/played" and body.get("of"):
            answers[body["of"]].append((at, body.get("level") or 0, body.get("to") or 0, max(0, (body.get("end_us") or 0) - (body.get("start_us") or 0)) / 1e6))
        elif topic == "hearing/turn":
            turns.setdefault(body["line"], at)
        elif topic == "hearing/line":
            if body.get("final"):
                one = heard.setdefault(body["line"], {})
                number = (body.get("sound") or {}).get("voice")
                one.update(words=body.get("words") or "", sure=body.get("person_sure"), db=(body.get("sound") or {}).get("over_room_db"), ms=(body.get("sound") or {}).get("for_ms"))
                if number is not None and not one.get("righted"):
                    one["voice"] = number
            for known in body.get("voices") or []:
                heard.setdefault(known["of"], {}).update(voice=known.get("voice"), righted=True)
        elif topic == "voice/saying":
            saying[body.get("of")][body.get("from", 0)] = body.get("words") or ""
        elif topic == "voice/line" and body.get("text"):
            texts.append((at, body.get("ask"), body["text"]))
        elif topic == "ears/level" and body.get("level_db") is not None:
            levels.append((at, body["level_db"], body.get("own_voice")))
        elif topic == "ears/classes" and body.get("kinds"):
            kinds.append((at, body["kinds"], body.get("own_voice")))
    numbered = {line: one.get("voice") for line, one in heard.items() if one.get("voice") is not None}
    theirs = [turns[line] for line, number in numbered.items() if number in second and line in turns]
    ours = {numbered[line] for line, at in turns.items() if line in numbered and any(since - 200 <= at <= until for since, until, _ in said)} - second
    broke, known = [], []
    for of, rows in answers.items():
        rows.sort()
        if max(level for _, level, *_ in rows) <= 0.02:
            continue
        for t, level, _, long in rows:
            into = (t - rows[0][0]) / 1000
            spoke[next(n for n, (low, high) in enumerate(SECONDS) if low <= into < high)] += long if level > 0 else 0
        # By its ask, else the one told first once its sound was over.
        whole = next((text for _, ask, text in texts if ask == of), None) or next((text for t, ask, text in texts if ask is None and 0 <= t - rows[-1][0] <= 3_000), None)
        for line, at in turns.items():
            before = [n for n, row in enumerate(rows) if row[0] <= at + 30]
            if not before or at > rows[-1][0] or at - rows[before[-1]][0] > 200 or rows[before[-1]][1] <= 0 and before[-1] == 0:
                continue
            one = heard.get(line, {})
            told = just_said(saying[of], rows, at, max(one.get("ms") or 0, 500)) if saying[of] else about_then(whole, rows, at)
            its = words(one.get("words"))
            near = [(kind, own) for t, kind, own in kinds if at <= t <= at + max(one.get("ms") or 0, 500) + 1_000]
            facts = dict(line=line, at=at, of=len(its), own=stands_in(its, told) if told else None, into=(at - rows[0][0]) / 1000, sure=one.get("sure"), db=one.get("db"), ms=one.get("ms"), rise=rise(levels, at),
                         case=next((case for since, until, case in reversed(said) if since <= at), None), ears=sorted({str(own) for _, own in near}))
            if any(since - 200 <= at <= until + 1_500 for since, until, _ in said):
                if any(since - 200 <= at <= until for since, until, _ in said):
                    known.append(facts)
                continue
            top = max((kind for kind, _ in near for kind in kind if not any(voice in kind["name"].lower() for voice in VOICES)), key=lambda kind: kind["score"], default=None)
            loudest = max((kind for kind, _ in near for kind in kind), key=lambda kind: kind["score"], default=None)
            n, own, number = facts["of"], facts["own"] or 0, one.get("voice")
            if n == 0:
                opened[next(k for k, (low, high) in enumerate(SECONDS) if low <= max(facts["into"], 0) < high)] += 1
            if number in second or number is None and any(abs(at - other) <= TALK_S * 1000 for other in theirs) and facts["own"] is not None and own < max(n, 1):
                name = "the second lamp"
            elif number is not None and number in ours:
                name = "one of our voices"
            elif n and facts["own"] is None:
                name = "NOT TO BE TOLD, what the lamp said isn't there"
            elif its_own(n, own):
                name = "the lamp itself"
            elif n == 1 and own == 1:
                name = "perhaps the lamp, one word"
            elif n >= 2 and own * 2 < n:
                name = "somebody"
            elif n == 0 and top and top is loudest and top["score"] >= NOISE:
                name = f"a noise: {top['name']}"
            else:
                name = "can't tell"
            broke.append(dict(facts, name=name))
    return broke, known, seen, spoke, opened


def main(args):
    second, folders = set(), []
    while args:
        one = args.pop(0)
        second.add(int(args.pop(0))) if one == "--second" else folders.append(one)
    all_, sums, spoken, without = [], collections.Counter(), collections.Counter(), collections.Counter()
    for folder in folders:
        broke, known, seen, spoke, opened = read(folder, second)
        spoken.update(spoke), without.update(opened)
        print(f"\n{os.path.basename(os.path.normpath(folder))}: {len(broke)} lines of nobody's played over an answer. Not in the record: "
              + (", ".join(topic for topic in ("hearing/turn", "hearing/line", "speaker/played", "voice/saying", "voice/line", "ears/level", "ears/classes") if not seen[topic]) or "nothing"))
        print("| when | behind case | s into the answer | whose | words, of them the lamp's | speech ms | a person, of 100 | dB over the room | rose by dB | the ears: its own? |\n|---|---|---:|---|---:|---:|---:|---:|---:|---|")
        for one in sorted(broke, key=lambda one: one["at"]):
            when = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
            up = "–" if one["rise"] is None else f"{one['rise']:.0f}"
            show = lambda value: "–" if value is None else value
            print(f"| {when} | {one['case']} | {one['into']:.1f} | {one['name']} | {one['of']}, {show(one['own'])} | {show(one['ms'])} | {show(one['sure'])} | {show(one['db'])} | {up} | {' '.join(one['ears']) or '–'} |")
            sums[one["name"]] += 1
        all_ += broke
        print(f"for comparison, played lines that began over its voice: {len(known)}; a person {middle([one['sure'] for one in known])}, dB over the room {middle([one['db'] for one in known])}, rose by {middle([one['rise'] for one in known])}; "
              f"{sum(its_own(one['of'], one['own']) for one in known if one['own'] is not None)} of {sum(one['of'] >= 2 and one['own'] is not None for one in known)} would pass for the lamp's own words")
    print("\nall together: " + ", ".join(f"{name} {n}" for name, n in sums.most_common()) + f" · of {len(all_)}")
    print("\n| seconds into the answer | lines without a word | minutes of its voice then | for each minute |\n|---|---:|---:|---:|")
    for n, (low, high) in enumerate(SECONDS):
        print(f"| {low} to {high if high < 1 << 30 else 'its end'} | {without[n]} | {spoken[n] / 60:.1f} | {60 * without[n] / spoken[n] if spoken[n] else 0:.1f} |")
    return all_


def test():
    with tempfile.TemporaryDirectory() as folder:
        rows = []
        put = lambda at, topic, body: rows.append(dict(t=topic, at=at, b=body))
        t0 = 1_798_500_000_000
        put(t0, "voice/saying", {"of": "a", "at": 0, "words": "The moon has no light of its own,", "from": 0})
        put(t0 + 3_000, "voice/saying", {"of": "a", "at": 34, "words": "it shines by the sun.", "from": 16_000 * 13})
        put(t0 + 3_000, "voice/saying", {"of": "a", "at": 56, "words": "A cat came by the moon", "from": 16_000 * 25})
        put(t0 + 3_000, "voice/saying", {"of": "a", "at": 79, "words": "and it sat there.", "from": 16_000 * 33})
        for n in range(1_200):
            put(t0 + n * 100, "speaker/played", {"of": "a", "level": 0.2, "to": (n + 1) * 1_600, "start_us": n * 100_000, "end_us": (n + 1) * 100_000})
            put(t0 + n * 100, "ears/level", {"level_db": -20.0 if 70 <= n % 100 <= 75 else -40.0, "own_voice": True})
        # Nobody's line may open where nothing sounds, and none counts behind a silent ask.
        for n in range(20):
            put(t0 + 200_000 + n * 100, "speaker/played", {"of": "silent", "level": 0.0})

        def line(name, at, words_, voice=None, better=None, **more):
            put(t0 + at, "hearing/turn", {"line": name, "state": "talking"})
            put(t0 + at + 900, "hearing/turn", {"line": name, "state": "ended"})
            put(t0 + at + 1_000, "hearing/line", {"line": name, "final": True, "words": words_, "person_sure": 50, "sound": {"for_ms": 600, "over_room_db": 12, "voice": voice}, "voices": better or [], **more})
        line("own", 7_000, "of its own")
        line("own-most", 17_000, "it shines by a sun")
        line("own-one", 27_000, "moon")
        line("lamp2", 37_000, "I have kept that for you", voice=77)
        line("lamp2-near", 41_000, "and more of it")
        line("person", 57_000, "did you call him yesterday")
        line("noise", 67_000, None)
        line("quiet", 77_000, None)
        line("played", 88_000, "what time is it", voice=5)
        line("late", 97_000, "well then", voice=6, better=[{"of": "late", "voice": 5}])
        line("half", 107_000, "and it goes on")
        # Said long before: no longer the lamp's own.
        line("long-ago", 113_000, "of its own")
        line("outside", 150_000, "nobody spoke then")
        line("silent", 200_500, "nor here")
        put(t0 + 67_600, "ears/classes", {"kinds": [{"name": "Door", "score": 0.7}, {"name": "Speech", "score": 0.4}], "own_voice": "clear"})
        put(t0 + 77_600, "ears/classes", {"kinds": [{"name": "Speech", "score": 0.7}, {"name": "Door", "score": 0.5}], "own_voice": "present"})
        with gzip.open(folder + "/bus.jsonl.gz", "wt") as file:
            file.write("\n".join(map(json.dumps, rows)))
        with open(folder + "/cases.jsonl", "w") as file:
            file.write(json.dumps({"id": "far-01", "said": [{"from": t0 + 87_900, "to": t0 + 89_500}]}) + "\n")
        broke, known, _, spoke, opened = read(folder, {77})
        named = {one["line"]: one["name"] for one in broke}
        assert named == {"own": "the lamp itself", "own-most": "the lamp itself", "own-one": "perhaps the lamp, one word", "lamp2": "the second lamp", "lamp2-near": "the second lamp", "person": "somebody",
                         "noise": "a noise: Door", "quiet": "can't tell", "late": "one of our voices", "half": "can't tell", "long-ago": "somebody"}, named
        assert sum(opened.values()) == 2 and opened[len(SECONDS) - 1] == 2 and round(spoke[1], 3) == 1 and round(sum(spoke.values())) == 120, (opened, spoke)
        assert [one["line"] for one in known] == ["played"], known
        by = {one["line"]: one for one in broke}
        assert by["own"]["rise"] == 20 and by["late"]["case"] == "far-01" and by["own"]["case"] is None, by
        assert by["quiet"]["ears"] == ["present"], by["quiet"]
        # Without its number the second lamp is somebody: no name is made up for it.
        assert {one["line"]: one["name"] for one in read(folder, set())[0]}["lamp2"] == "somebody"
        main([folder, "--second", "77"])
        # As the lists are kept: nothing of what it was saying. Then no line with words is called its own, and none somebody's.
        bare = [row for row in rows if row["t"] != "voice/saying"]

        def again(more):
            with gzip.open(folder + "/bus.jsonl.gz", "wt") as file:
                file.write("\n".join(map(json.dumps, bare + more)))
            return {one["line"]: one["name"] for one in read(folder, {77})[0]}
        named = again([])
        assert {named[line] for line in ("own", "own-most", "own-one", "person", "half", "long-ago")} == {"NOT TO BE TOLD, what the lamp said isn't there"}, named
        assert (named["lamp2"], named["late"], named["noise"], named["quiet"]) == ("the second lamp", "one of our voices", "a noise: Door", "can't tell"), named
        # With the whole answer told at its end, as evenly spoken as 120 words in 120 s: what stands there about then.
        text = " ".join(f"w{n}" for n in range(120)).replace("w7 w8 w9", "of its own").replace("w28", "moon")
        named = again([dict(t="voice/line", at=t0 + 120_100, b=dict(text=text, ask="a"))])
        assert (named["own"], named["own-one"], named["person"], named["long-ago"]) == ("the lamp itself", "perhaps the lamp, one word", "somebody", "somebody"), named
        os.remove(folder + "/cases.jsonl")
        assert {one["line"] for one in read(folder, {77})[0]} >= {"played", "own"}, "a day has no cases"
        assert {one["line"] for one in read(folder + "/bus.jsonl.gz", {77})[0]} >= {"played", "own"}, "nor has one file"
    print("OK")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
