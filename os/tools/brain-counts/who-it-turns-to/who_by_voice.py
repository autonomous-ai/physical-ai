#!/usr/bin/env python3
"""Could the number of a voice say whose face a line came from, where no lips can be read? From a day's record. No model is asked and nothing is written; it prints
counts alone: no word, no number of anybody.

    python3 -B -I who_by_voice.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I who_by_voice.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not; of it `world/state` alone. Its `happened` has each line, as it is
known in the end: the number of its voice (`heard.sound.voice`, and `sure` where that is a guess), the face the eyes saw saying it, or that nobody in view did.

The rule that is tried: a voice is theirs whose face was seen to say the last line of that voice. A line of that voice is then theirs, if they are in view as it begins. It is
asked before the line's own face is taken in, so a line never answers for itself. Nobody's voice is learned from who merely sits there.

Bars, before any run: of the lines whose face the eyes know too, it says the same in 19 of 20, of at least 20; and of the lines with somebody near in view of whom
nobody knows who said them, it gives an answer to 1 in 5. Both, or it isn't built.
"""
import argparse, base64, bisect, collections, datetime, gzip, json, re  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
WORLD = "world/state"
SURE = 99       # `HeardSound::SURE`: under it a number is a guess; with none said it isn't known to be one (`a_guess`)


def messages(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] != WORLD:
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
                    elif "b" in one:
                        yield one["at"], one["b"]
                except (ValueError, KeyError):
                    continue
        except EOFError:        # one still being written
            pass


def gather(states):
    """The lines as they are known in the end, and who was near in view when; and whom each number of a face was told as."""
    lines, there, whose, ahead = {}, [], {}, None
    for at, state in states:
        near = set()
        for one in state.get("people") or []:
            face = one.get("face") or {}
            for n in [face.get("n"), *(face.get("was") or [])]:
                if n is not None:
                    whose[n] = one["track"]
            if one.get("near"):
                near.add(one["track"])
        there.append((at, near))
        for told in (state.get("happened") or {}).get("entries") or []:
            if isinstance(told.get("at_us"), int):
                off = at * 1000 - told["at_us"]
                ahead = off if ahead is None else min(ahead, off)
            if told.get("kind") == "heard" and told.get("heard") and told.get("ref"):
                lines[told["ref"], told["at_us"]] = told
    return sorted(lines.values(), key=lambda told: told["at_us"]), there, whose, ahead or 0


def runs(states):
    """The states of each run of the lamp by itself: its clock begins at nothing with each, and so do the numbers of its voices and faces. One offset over a power cut put every line behind it hours too early (the laptop team on #13122, 29 Dec).
    The world counts its states from one with each start."""
    out, last = [[]], None
    for at, state in states:
        seq = state.get("seq")
        if seq is not None:
            if last is not None and seq < last:
                out.append([])
            last = seq
        out[-1].append((at, state))
    return out


def count(states):
    did, voices, gaps = collections.Counter(), 0, []
    for one in runs(states):
        its, known, after = count_run(one)
        did += its
        voices += known
        gaps += after
    return did, voices, sorted(gaps)


def count_run(states):
    lines, there, whose, ahead = gather(states)
    times = [at for at, _ in there]
    did, theirs, gaps = collections.Counter(), {}, []
    for told in lines:
        heard = told["heard"]
        if not (heard.get("words") or "").strip():
            continue
        did["lines with words"] += 1
        began = told.get("since_us") or told["at_us"]
        look = bisect.bisect_right(times, (began + ahead) // 1000) - 1
        near = there[max(look, 0)][1]
        sound = heard.get("sound") or {}
        voice = sound.get("voice")
        if voice is not None:
            did["with a voice's number"] += 1
        sure = voice is not None and (sound.get("sure") is None or sound["sure"] >= SURE)
        did["and it's no guess"] += sure
        face = whose.get((told.get("face") or {}).get("n"))
        did["somebody near in view"] += bool(near)
        said = theirs.get(voice) if sure else None
        answer = said[0] if said and said[0] in near else None
        if face:
            did["the eyes know who said it"] += 1
            if answer:
                did["both know"] += 1
                did["the same"] += answer == face
        elif heard.get("unseen"):
            did["nobody in view said it"] += 1
            did["and the voice says somebody who is there"] += bool(answer)
        elif near:
            did["open"] += 1
            did["open, and it has a sure number"] += sure
            did["open, and the voice says who"] += bool(answer)
            did["open, two and more near"] += len(near) > 1
            did["open, two and more near, and the voice says who"] += len(near) > 1 and bool(answer)
            if answer:
                gaps.append((told["at_us"] - said[1]) / 6e7)
        if face and sure:
            theirs[voice] = face, told["at_us"]
    return did, len(theirs), sorted(gaps)


def show(did, voices, gaps):
    print("| | lines |\n|---|---:|")
    for what in ("lines with words", "with a voice's number", "and it's no guess", "somebody near in view", "the eyes know who said it", "both know", "the same", "nobody in view said it",
                 "and the voice says somebody who is there", "open", "open, and it has a sure number", "open, and the voice says who", "open, two and more near", "open, two and more near, and the voice says who"):
        print(f"| {what} | {did[what]} |")
    print(f"\n- voices with a face: {voices}" + (f" · from the line it was learned by to the one it answers: {gaps[len(gaps) // 2]:.1f} min in the middle, {gaps[-1]:.0f} at the most" if gaps else ""))
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    print(f"- the same in 19 of 20, of at least 20: {did['the same']} of {did['both know']}, {word(did['both know'] >= 20 and did['the same'] * 20 >= did['both know'] * 19)}")
    print(f"- an answer to 1 in 5 of the open ones: {did['open, and the voice says who']} of {did['open']}, {word(did['open'] and did['open, and the voice says who'] * 5 >= did['open'])}")
    print("- *the lines nobody in view said, of which the voice says that somebody there did, are its wrong ones too, or the lips'*")


def test():
    people = [{"track": "a", "near": True, "face": {"n": 1, "ids": ["f1"]}}, {"track": "b", "near": True, "face": {"n": 2, "ids": ["f2"], "was": [9]}}]

    def line(n, voice, face=None, sure=None, unseen=False, words="Hi."):
        sound = {"voice": voice, **({"sure": sure} if sure is not None else {})}
        return {"kind": "heard", "ref": f"l-{n}", "at_us": n * 1_000_000, "since_us": n * 1_000_000 - 500_000, "heard": {"words": words, "sound": sound, "unseen": unseen},
                **({"face": {"n": face}} if face else {})}

    def play(*lines, people=people):
        states = [(1000 * n, {"people": people, "happened": {"entries": list(lines[max(0, n - 4):n])}}) for n in range(len(lines) + 2)]
        return count(states)
    did, voices, _ = play(line(1, 7, face=1), line(2, 7), line(3, 8), line(4, 7, face=1), line(5, 7, face=2), line(6, 7), line(7, 7, unseen=True), line(8, 7, words=""))
    assert voices == 1 and (did["open"], did["open, and the voice says who"]) == (3, 2), did
    assert (did["both know"], did["the same"], did["and the voice says somebody who is there"]) == (2, 1, 1), did
    did, *_ = play(line(1, 7, face=9), line(2, 7, face=2), line(3, 7, sure=SURE - 1), line(4, 7, sure=SURE))
    assert (did["both know"], did["the same"], did["open, and it has a sure number"]) == (1, 1, 1), "a number they had before is theirs, and a guess says nothing"
    did, *_ = play(line(1, 7, face=1), line(2, 7), people=people[1:])
    assert did["open, and the voice says who"] == 0, "whoever isn't there said nothing"
    # The lamp begins anew an hour later, its clock at nothing: the second run's lines lie among its own faces, and a voice's number is another's.
    def run(first, *lines, people=people):
        return [(first + 1000 * n, {"seq": n + 1, "people": people, "happened": {"entries": list(lines[max(0, n - 4):n])}}) for n in range(len(lines) + 2)]
    both = run(0, line(1, 7, face=1), line(2, 7), people=people[:1]) + run(3_600_000, line(1, 7), line(2, 8), people=people)
    did, voices, _ = count(both)
    assert (did["somebody near in view"], did["open"], did["open, and the voice says who"], did["open, two and more near"], voices) == (4, 3, 1, 2, 1), did
    assert count_run(both)[0]["open, two and more near"] == 0, "with one clock they lie in the first run"
    show(*play(line(1, 7, face=1), line(2, 7)))
    print("\ntest: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    states = (one for name in args.files for one in messages(name) if (ends[0] is None or one[0] >= ends[0]) and (ends[1] is None or one[0] <= ends[1]))
    show(*count(sorted(states, key=lambda one: one[0])))


if __name__ == "__main__":
    main()
