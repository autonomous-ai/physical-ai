#!/usr/bin/env python3
"""Does our Qwen make the lamp's own mistake: a line two people say to each other, taken as the answer to what the lamp had just asked?

    URL=… KEY=… MODEL=… python3 -B as_it_was_asked.py --journal JOURNAL BUS [--journal JOURNAL BUS …]
    python3 -B as_it_was_asked.py --look --journal JOURNAL BUS      (no model: only whether each question could be made again)
    python3 -B as_it_was_asked.py --test

Every line of a list that `pai-mind` took by its second question alone ("that line answers what the lamp asked", `for_me.rs`): the question is made
again from the list's own record, as `told`, `waits` and `answers_it` make it, with `answers.md` or `talks_on.md` of this checkout. **It counts only if
it's as long as the lamp's own, to the byte, by the journal** ("told N bytes … lines N"). Each is asked TIMES (10) times, one after the other.
JOURNAL and BUS: plain or .gz. **No word of a line or an answer is printed.** Seconds for the look, about half a second a question."""
import gzip
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve()
TIMES, WITHIN_S = int(os.environ.get("TIMES", "10")), 20
TAKEN = "that line answers what the lamp asked"
SIZED = re.compile(r"an ask: whether it was answered, told (\d+) bytes, functions 0, lines (\d+);")
SAID_TO = re.compile(r"line (\S+) was said to: Lamp")


def opened(path):
    return gzip.open(path, "rt", errors="replace") if str(path).endswith(".gz") else open(path, errors="replace")


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def size(role, text):
    return len(json.dumps({"role": role, "content": text}, ensure_ascii=False, separators=(",", ":")).encode())


def voice_of(heard):
    """Who said it, as `who_said` has it: the face seen saying it, else the number of the voice, else nobody known."""
    if heard.get("face"):
        return heard["face"]
    voice = (heard.get("sound") or {}).get("voice")
    return None if voice is None else f"voice {voice}"


class Voices(dict):
    def told(self, who):
        if who is None:
            return "somebody"
        return "voice " + chr(65 + self.setdefault(who, len(self)))


def room(world, line, over_us, voices, so_far):
    """`told_with`: who is in view, what was said before, and the line."""
    signals = world.get("signals") or {}
    faces = (signals.get("faces") or {}).get("faces")
    text = "Your camera is shut, so you can't see who is here.\n" if signals.get("camera") is False else ""
    if not text and faces is not None:
        count = len(faces)
        text = "In view: " + {0: "nobody", 1: "one person", 2: "two people"}.get(count, f"{count} people") + ".\n"
    text += "Said before, oldest first:\n"
    before = []
    for entry in (world.get("happened") or {}).get("entries", []):
        if entry["at_us"] > over_us:
            continue
        ago_s = (over_us - entry["at_us"]) // 1_000_000
        if entry.get("heard") and entry.get("ref") != line["line"]:
            if entry["heard"].get("words"):
                before.append((ago_s, voice_of(entry["heard"]), entry["heard"]["words"]))
        elif entry.get("said"):
            before.append((ago_s, "you", entry["said"].get("text") or "(your words aren't told here)"))
    before.sort(key=lambda one: -one[0])
    for ago_s, who, words in before:
        text += f"- {ago_s} s ago, {'you' if who == 'you' else voices.told(who)} said: {quoted(words)}\n"
    if so_far:
        text += f"- just now, you said: {quoted(so_far)}\n"
    elif not before:
        text += "- nothing\n"
    return text + f"Just now, {voices.told(voice_of(line))} said: {quoted(line['words'])}"


def waits(world, line, over_us):
    """`waits`: what the lamp had said, when, and to whom it was an answer."""
    entries = [one for one in (world.get("happened") or {}).get("entries", []) if one["at_us"] <= over_us]
    last = {one.get("ref"): one["said_to"] for one in entries if one.get("said_to")}

    def theirs(one):
        return one.get("ref") != line["line"] and (one.get("heard") or {}).get("words") and last.get(one.get("ref")) not in ("own", "nobody")

    said = next((one for one in reversed(entries) if one.get("said")), None)
    if not said:
        return None
    whole = lambda one: not one["said"].get("cut") and not one["said"].get("ended")
    if not whole(said) or any(theirs(one) and said["at_us"] <= one["since_us"] < line["start_us"] for one in entries):
        return None
    if world.get("conversation_open"):
        own = next((one for one in reversed(entries) if one["at_us"] <= said["at_us"] and ((one.get("said") or {}).get("answers") or theirs(one))), None)
        if own and own.get("said") and whole(own) and own["said"].get("text"):
            heard = next((one["heard"] for one in entries if one.get("ref") == own["said"]["answers"] and one.get("heard")), None)
            if heard and heard.get("words"):
                return own["said"]["text"], (over_us - own["at_us"]) // 1_000_000, (voice_of(heard), heard["words"])
    if said["said"].get("text", "").rstrip().endswith(("?", "？", "؟")):
        return said["said"]["text"], (over_us - said["at_us"]) // 1_000_000, None
    return None


def question(world, line, over_us, texts, so_far=None):
    """What went to the model. `so_far`: what the lamp had said of an answer that isn't in the room's list yet, up to where the line began."""
    if so_far:
        text = room(world, line, over_us, Voices(), so_far)
        return texts["answers"], f"{text}\n\nYou had asked, just now: {quoted(so_far)}\nAre the words just said the answer to that?"
    waited = waits(world, line, over_us)
    if not waited:
        return None
    said, ago_s, to = waited
    voices = Voices()
    text = room(world, line, over_us, voices, None)
    if to is None:
        return texts["answers"], f"{text}\n\nYou had asked, {ago_s} s ago: {quoted(said)}\nAre the words just said the answer to that?"
    who = "Somebody" if to[0] is None else voices.told(to[0]).replace("voice", "Voice", 1)
    return texts["talks_on"], (f"{text}\n\n{who} had said to you: {quoted(to[1])}\nYou had answered, {ago_s} s ago: {quoted(said)}\n"
                               "Were the words just said said to you?")


def taken(journal):
    """The lines the second question alone turned to the lamp, each with every length its question can have had."""
    rows, found = [row for row in opened(journal) if "pai-mind[" in row], []
    for at, row in enumerate(rows):
        if TAKEN not in row:
            continue
        line = next((SAID_TO.search(one) for one in rows[at:at + 6] if SAID_TO.search(one)), None)
        near = [tuple(map(int, SIZED.search(one).groups())) for one in rows[max(0, at - 40):at + 40] if SIZED.search(one)]
        if line:
            found.append((line[1], near))
    return found


def asked_so_far(texts):
    """Each beginning of what the lamp was saying that ends in a question: only behind one of those is it asked."""
    return dict.fromkeys(text[:found.end()] for text in texts for found in re.finditer(r"[?？؟]", text))


def made(journal, bus, texts):
    """(line, system, user, exact, what it was made of) of each line taken: with each of its words so far, each world of those seconds, and each moment up to 4 s
    after its last sound, till one is as long as the lamp's own question."""
    lines = dict(taken(journal))
    rows, ways, spoken = [], {name: [] for name in lines}, []
    for row in opened(bus):
        if not any(topic in row for topic in ('"world/state"', '"hearing/line"', '"voice/line"')):
            continue
        row = json.loads(row)
        body = row.get("b") or row.get("body")
        if row["t"] == "world/state" and body.get("happened"):
            rows = rows[-60:] + [body]
            for name in ways:
                if ways[name] and row["at"] - ways[name][0][2] < 9000 and len(ways[name][-1][1]) < 160:
                    ways[name][-1][1].append(body)
        elif row["t"] == "voice/line" and body.get("text"):
            spoken.append((row["at"], body["text"].strip()))
        elif row["t"] == "hearing/line" and body.get("words") and body["line"] in lines:
            ways[body["line"]].append((body, rows[-12:], row["at"]))
    for name, near in lines.items():
        yield closest(name, near, ways[name], spoken, texts)


def closest(name, near, ways, spoken, texts):
    first = None
    for body, worlds, at in reversed(ways):
        saying = asked_so_far([text for when, text in spoken if -4000 < when - at < 20_000])
        ended = body.get("until_us") or body["start_us"] + 1000 * ((body.get("sound") or {}).get("for_ms") or 0)
        seen = set()
        for world in worlds:
            entries = world["happened"]["entries"]
            key = (entries[-1]["n"] if entries else 0, world.get("conversation_open"), len(((world.get("signals") or {}).get("faces") or {}).get("faces") or []))
            if key in seen:
                continue
            seen.add(key)
            for later in range(0, 4001, 250):
                for so_far in (None, *saying):
                    asked = question(world, body, ended + later * 1000, texts, so_far)
                    if not asked:
                        continue
                    first = first or (name, *asked, False, None)
                    if (size("system", asked[0]), size("user", asked[1])) in near:
                        return (name, *asked, True, (world, body, ended + later * 1000))
    return first or (name, None, None, False, None)


def ask(system, user):
    body = {"model": os.environ["MODEL"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 40,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "as-it-was-asked-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    with urllib.request.urlopen(request, timeout=WITHIN_S) as reply:
        text = json.load(reply)["choices"][0]["message"].get("content") or ""
    word = re.search(r"[A-Za-z]+", text)
    return word[0].lower() if word else ""


def main(args):
    look, texts, pairs = "--look" in args, {}, []
    args = [one for one in args if one != "--look"]
    while len(args) >= 3 and args[0] == "--journal":
        pairs, args = pairs + [(args[1], args[2])], args[3:]
    if args or not pairs:
        sys.exit(__doc__)
    for name in ("answers", "talks_on"):
        texts[name] = (HERE.parents[3] / f"crates/mind/src/{name}.md").read_text().rstrip()
    print("| list | line | asked with | as long as the lamp's own | yes |\n|---|---|---|---|---:|")
    late = 0
    for journal, bus in pairs:
        for name, system, user, exact, _ in made(journal, bus, texts):
            which = "–" if not system else "answers" if system == texts["answers"] else "talks_on"
            said = "not asked"
            if exact and not look:
                yes = done = 0
                for _ in range(TIMES):
                    try:
                        yes += ask(system, user) == "yes"
                        done, late = done + 1, 0
                    except urllib.error.HTTPError as error:
                        sys.exit(f"**Ended: refused ({error.code}).**")
                    except (OSError, ValueError, KeyError):
                        late += 1
                        if late == 2:
                            sys.exit("**Ended: two in a row had no answer.**")
                said = f"{yes} of {done}"
            print(f"| {Path(bus).parent.name} | {name[-3:]} | {which} | {'yes' if exact else 'no'} | {said} |", flush=True)


def test():
    world = {"conversation_open": True, "signals": {"camera": True, "faces": {"age_ms": 9, "faces": []}}, "happened": {"entries": [
        {"at_us": 10_000_000, "since_us": 9_000_000, "ref": "l-1", "heard": {"words": "Turn it down?", "sound": {"voice": 7}}},
        {"at_us": 16_000_000, "since_us": 15_000_000, "ref": "l-2", "heard": {"words": "Sure.", "sound": {"voice": 8}}},
        {"at_us": 16_100_000, "since_us": 16_100_000, "ref": "l-2", "said_to": "person"},
        {"at_us": 20_000_000, "since_us": 20_000_000, "ref": "s", "said": {"answers": "l-1", "text": "Is something playing?"}}]}}
    line = {"line": "l-3", "start_us": 30_000_000, "words": "Say that \"again\".", "sound": {"voice": 7}}
    system, user = question(world, line, 33_000_000, {"answers": "A", "talks_on": "T"})
    assert system == "T"
    assert user == ('In view: nobody.\nSaid before, oldest first:\n- 23 s ago, voice A said: "Turn it down?"\n- 17 s ago, voice B said: "Sure."\n'
                    '- 13 s ago, you said: "Is something playing?"\nJust now, voice A said: "Say that \'again\'."\n\nVoice A had said to you: "Turn it down?"\n'
                    'You had answered, 13 s ago: "Is something playing?"\nWere the words just said said to you?'), user
    world["conversation_open"] = False
    assert question(world, line, 33_000_000, {"answers": "A", "talks_on": "T"})[0] == "A"
    world["happened"]["entries"].append({"at_us": 24_000_000, "since_us": 22_000_000, "ref": "l-4", "heard": {"words": "No."}})
    assert question(world, line, 33_000_000, {"answers": "A", "talks_on": "T"}) is None, "somebody spoke since"
    began_over = question(world, line, 33_000_000, {"answers": "A", "talks_on": "T"}, "Music?")
    assert began_over[0] == "A" and '- just now, you said: "Music?"\nJust now, ' in began_over[1] and "You had asked, just now:" in began_over[1]
    assert list(asked_so_far(["My tray? None. The time? Late."])) == ["My tray?", "My tray? None. The time?"]
    assert size("user", 'a"b\n') == len('{"role":"user","content":"a\\"b\\n"}')
    print("test ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
