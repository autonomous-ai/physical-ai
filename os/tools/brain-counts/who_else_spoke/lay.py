#!/usr/bin/env python3
"""Lays the lines of `count.py` from records: lay.py PIECES OUT

PIECES is a list of moments cut out of the lamp's record, each {set, want, line, judge, hl: the line as heard, world: `world/state`
just before it was asked about, so_far: what of the lamp's answer had sounded as they began, if the room's list hasn't it yet}. Out
comes one line of JSON each: what `for_me::told_with` tells of it, and the facts. People's words are in both files: neither leaves the
Mac they were made on."""
import collections
import json
import sys

QUESTION = ("?", "？", "؟")


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def who_of(part, entries, people):
    """`for_me::who_said`: the face that said it, else the one that voice was last seen with, else the voice."""
    voice = (part.get("sound") or {}).get("voice")
    face = part.get("face")
    if not face and voice is not None:
        for entry in reversed(entries):
            heard = entry.get("heard") or {}
            if heard.get("face") and (heard.get("sound") or {}).get("voice") == voice:
                face = heard["face"]
                break
    if face:
        for person in people:
            if person.get("track") == face or face in (person.get("ids") or []):
                return person["track"]
        return face
    return None if voice is None else f"voice {voice}"


def lay(piece):
    world, line = piece["world"], piece["hl"]
    entries, people = world["happened"]["entries"], world.get("people") or []
    over = world["at_ms"] * 1000
    entries = [entry for entry in entries if entry["at_us"] <= over]
    letters = {}

    def told(who):
        if who == "you":
            return "you"
        if who is None:
            return "somebody"
        return "voice " + chr(65 + letters.setdefault(who, len(letters)))

    def last_of(ref, key):
        return next((entry[key] for entry in reversed(entries) if ref and entry.get("ref") == ref and entry.get(key) is not None), None)

    def theirs(entry):
        heard = entry.get("heard") or {}
        return bool(heard.get("words")) and entry.get("ref") != line["line"] and last_of(entry.get("ref"), "said_to") not in ("own", "nobody")

    def whole(said):
        return not said.get("cut") and not said.get("ended")

    faces = ((world.get("signals") or {}).get("faces") or {}).get("faces")
    seen = None if faces is None else len(faces)
    if (world.get("signals") or {}).get("camera") is False:
        view = "Your camera is shut, so you can't see who is here.\n"
    else:
        view = {None: "", 0: "In view: nobody.\n", 1: "In view: one person.\n", 2: "In view: two people.\n"}.get(seen, f"In view: {seen} people.\n")
    text = view + "Said before, oldest first:\n"
    for entry in sorted((e for e in entries if (e.get("heard") or {}).get("words") and e.get("ref") != line["line"] or e.get("said")), key=lambda e: e["at_us"]):
        said = entry.get("said")
        who = "you" if said else who_of(entry["heard"], entries, people)
        text += f"- {(over - entry['at_us']) // 1000000} s ago, {told(who)} said: {quoted(said['text'] if said else entry['heard']['words'])}\n"
    mine = who_of(line, entries, people)
    so_far = piece.get("so_far")
    if so_far:
        text += f"- just now, you said: {quoted(so_far)}\n"
    text += f"Just now, {told(mine)} said: {quoted(line['words'])}"

    def ago(entry):
        return "just now" if so_far else f"{(over - entry['at_us']) // 1000000} s ago"

    # `for_me::waits`
    owns = [entry for entry in entries if entry.get("said")]
    if not owns and not so_far:
        return None, "it had said nothing"
    last = {"at_us": over, "said": {"text": so_far}} if so_far else owns[-1]
    if not so_far and any(theirs(e) and last["at_us"] <= e["since_us"] < line["start_us"] for e in entries):
        return None, "somebody had spoken since"
    if not whole(last["said"]):
        return None, "its last words were cut"
    answer, asks = None, last["said"]["text"].rstrip().endswith(QUESTION)
    if so_far and not asks and world.get("conversation_open"):
        newest = next((e for e in reversed(entries) if theirs(e)), None)
        if newest and last_of(newest.get("ref"), "to_the_lamp") is True:
            answer = (last, newest)
    elif not so_far and world.get("conversation_open"):
        for entry in reversed(entries):
            if entry["at_us"] > last["at_us"]:
                continue
            if theirs(entry):
                break
            if (entry.get("said") or {}).get("answers"):
                heard = next((e for e in entries if e.get("ref") == entry["said"]["answers"] and (e.get("heard") or {}).get("words")), None)
                if heard and whole(entry["said"]) and entry["said"]["text"]:
                    answer = (entry, heard)
                break
    if answer:
        entry, heard = answer
        kind, since = "talks_on", heard["since_us"]
        asker = who_of(heard["heard"], entries, people)
        name = told(asker)
        text += (f"\n\n{name[0].upper()}{name[1:]} had said to you: {quoted(heard['heard']['words'])}\n"
                 f"You had answered, {ago(entry)}: {quoted(entry['said']['text'])}\n")
        end = "Were the words just said said to you?"
        ref = heard.get("ref")
    elif asks:
        # Since the words its question was an answer to, if they are still told: those who talk beside it do so while it speaks.
        to = next((e for e in reversed(entries) if theirs(e) and last_of(e.get("ref"), "to_the_lamp") is True), None)
        kind, since, asker, ref = "answers", (to or last)["at_us"], None, (to or {}).get("ref")
        text += f"\n\nYou had asked, {ago(last)}: {quoted(last['said']['text'])}\n"
        end = "Are the words just said the answer to that?"
    else:
        return None, "its last words asked nothing, and no talk was open"

    def others(from_us):
        return [e for e in entries if theirs(e) and e.get("ref") != ref and e["at_us"] >= from_us and e["since_us"] < line["start_us"]
                and last_of(e.get("ref"), "to_the_lamp") is not True]

    def spoke(from_us, since_what):
        lines = others(from_us)
        if not lines:
            return f"Since {since_what} nobody has said anything to anybody else."
        last_of_it = (over - max(e["at_us"] for e in lines)) // 1000000
        return f"Since {since_what} people have talked with each other, the last of it {last_of_it} s ago."

    here = {None: "", 0: "You see nobody.", 1: "You see one person.", 2: "You see two people."}.get(seen, f"You see {seen} people.")
    two = f"{here} {spoke(last['at_us'], 'your last words')}".strip()
    same = ("You can't tell whether that was the same voice." if asker is None or mine is None
            else "That was the same voice." if asker == mine else "That was another voice.")
    asked = "they said that to you" if kind == "talks_on" else "somebody last said something to you"
    from_there = spoke(since, asked) + (f" {same}" if kind == "talks_on" else "")
    facts = {"since_last_words": len(others(last["at_us"])), "since_question": len(others(since)), "voice": same if kind == "talks_on" else None, "in_view": seen}
    return {"page": kind, "text": text, "end": end, "ways": {"today": "", "two_facts": two + "\n", "from_the_question": from_there + "\n"}, "facts": facts}, None


def main(argv):
    pieces = json.load(open(argv[0]))
    why, out, seen = collections.Counter(), [], set()
    for piece in pieces:
        key = (piece.get("list"), piece["line"], piece["want"])
        if key in seen:
            continue
        laid, missing = lay(piece)
        if laid is None:
            why[(piece["set"], piece["want"], missing)] += 1
            continue
        seen.add(key)
        out.append({"id": f"{piece.get('list', 'hours')}/{piece['line'][-8:]}", "set": piece["set"], "want": piece["want"], **laid})
    with open(argv[1], "w") as file:
        file.writelines(json.dumps(one) + "\n" for one in out)
    print("laid", dict(collections.Counter((one["set"], one["want"]) for one in out)))
    print("not laid", dict(why))
    for kind in ("since_last_words", "since_question", "voice", "in_view"):
        print(kind, dict(collections.Counter((one["set"], one["want"], str(one["facts"][kind])) for one in out if one["set"] != "left")))


if __name__ == "__main__":
    main(sys.argv[1:])
