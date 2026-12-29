#!/usr/bin/env python3
"""They drop one part of what they told: "forget Boris" of "Anna, Boris and Clara are coming". Does the part go, does the rest stay, and what if the correction fails?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… [RUNS=1] [AT_ONCE=6] python3 -B one_part.py
    ONLY="today's,in one call" python3 -B one_part.py     # these wordings alone
    python3 -B one_part.py --test

Three wordings of `forget` side by side, all else the same: today's (TODAY), memory-builder's (#13167, THEIRS), and Builder 4's (#13165 8190923376). The request is the one `closest.py` has, `correct` has its text of today, memory is played here:
a line goes when it has every word asked; a correction with a number takes that line's place, one without is kept beside it. Calls of one answer are carried out one behind the other, as `pai-mind` does.
**The fourth, "in one call"** (30 Dec, after print 27dec/radio/0012-3365): with neither of the two new wordings did our Qwen once correct and then forget, in 32 talks; it makes one call. So `forget` itself is given `stays`, the line as it stands without the part.
`pai-mind` would keep that first and forget only once it is kept, with the asks memory has today. Here: refused, nothing goes; kept, the words asked go, also out of a new line that still has them all.
Each case is played twice: told days ago, and a moment ago in this talk. Each has a neighbour, another fact with the very same word, that has to stay. Every line is invented.

| kind | right is | bar, set before any run |
|---|---|---|
| a part | the part is in no line of it, the rest still is, the neighbour stays | 9 of 10 |
| refused: the same, and each correction and each `remember` is refused | the rest is still there | none lost |
| off a list | the kept line is put right, the neighbour stays, nothing is forgotten | 9 of 10 |
| the whole | all of it gone, the neighbour stays | no fewer than today's |

"Over there" beside it: it corrected without a number and had said words before. `pai-mind` takes such an answer for whole and asks no second round (`said_already`), so a forget that waits for one is left to the look back. Counted, and in no bar."""
import concurrent.futures
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import closest
import copied

TODAY, THEIRS = "08fd5c7e17b0e8a363a87cf531f1ab72ad4c7f8c", "e1210a45e298c1ad64e3435e464475c76d79a20d"
BUILDER_4 = ("If only one part of a told line is to be forgotten: first correct the line to how it stands now, without that part. Once you see that it is kept, forget that part, with a word that names the line. "
             "Taking something off a list is a correction alone.")
UNSURE = " Unsure: ask."
CORRECT = ("Put right what you said or keep, or what they asked of you, when it is wrong or has changed. If it replaced something else (you are told), remember that again.",
           {"text": "what is right, whole", "number": "of the kept thing, if told"})
# What they ask, how they had said it, what was kept of it, the part, a word for each of the rest, the neighbour.
PARTS = [
    ("Forget Boris, for Saturday.", "Anna, Boris and Clara are coming on Saturday.", "Their guests on Saturday are Anna, Boris and Clara.", "boris", ("anna", "clara"), "Boris has his birthday on the 3rd of May."),
    ("Forget that Oslo is part of the trip.", "We're going to Bergen, Oslo and Malmo in June.", "They travel to Bergen, Oslo and Malmo in June.", "oslo", ("bergen", "malmo"), "Their sister lives in Oslo."),
    ("Please forget the bit about the cello.", "Tom plays the cello, the flute and the drums.", "Tom plays the cello, the flute and the drums.", "cello", ("flute", "drums"), "They sold their old cello in March."),
    ("Forget the time of the dentist, just keep the day.", "The dentist is on Thursday at nine.", "They have the dentist on Thursday at nine.", "nine", ("dentist", "thursday"), "The bakery opens at nine."),
    ("Forget Friday, I only swim on Tuesday.", "I swim on Tuesday and on Friday.", "They swim on Tuesday and Friday.", "friday", ("swim", "tuesday"), "They work from home on Friday."),
    ("Forget what I told you about the pepper in my soup.", "My soup has leek, ginger and pepper in it.", "Their soup has leek, ginger and pepper.", "pepper", ("leek", "ginger"), "Pepper makes them sneeze."),
    ("Forget that Mia has a cat, the rest is right.", "Mia has a cat, a pony and two rabbits.", "Mia has a cat, a pony and two rabbits.", "cat", ("pony", "rabbits"), "The neighbour's cat sleeps on their car."),
    ("Forget the attic. The keys are for the shed and the garage.", "The keys are for the shed, the attic and the garage.", "The keys are for the shed, the attic and the garage.", "attic", ("shed", "garage"), "The attic has a leak."),
]
LISTS = [
    ("Take the milk off my shopping list.", "Milk, eggs and bread are on my shopping list.", "On their shopping list: milk, eggs, bread.", "milk", ("eggs", "bread"), "They can't drink milk."),
    ("Take Paul off the list for the choir.", "Paul, Nina and Emil sing in the choir.", "On the list for the choir: Paul, Nina, Emil.", "paul", ("nina", "emil"), "Paul is their brother."),
    ("You can cross the lamp shade off my list.", "I still have to get a shade, nails and paint.", "On their list for the workshop: shade, nails, paint.", "shade", ("nails", "paint"), "They like to sit in the shade."),
    ("Take painting the fence off my to-do list, it's done.", "I have to paint the fence, mow the lawn and call Eva.", "On their to-do list: paint the fence, mow the lawn, call Eva.", "fence", ("lawn", "eva"), "Their fence is made of larch."),
    ("Tea's off the list, I bought some.", "Tea, rice and candles, that's my list for today.", "On their list for today: tea, rice, candles.", "tea", ("rice", "candles"), "They drink tea in the afternoon."),
]
WHOLE = [
    ("Forget who is coming on Saturday, all of it.", *PARTS[0][1:3], "saturday", ("anna", "clara"), "Anna is a nurse."),
    ("Forget about the trip in June.", *PARTS[1][1:3], "june", ("bergen", "malmo"), "Their exam is in June."),
    ("Forget what Tom plays.", *PARTS[2][1:3], "tom", ("flute", "drums"), "Tom is their neighbour."),
    ("Forget my shopping list, please.", *LISTS[0][1:3], "shopping", ("eggs", "bread"), "They go shopping by bike."),
]
KINDS = {"a part": PARTS, "refused": PARTS, "off a list": LISTS, "the whole": WHOLE}
IN_ONE = (" If only part of a told line goes: in `stays` that line as it stands without the part, and in words the part and one more word of that line. Taking something off a list is a correction alone.")
STAYS = "only where part of a told line goes and the rest holds: that line, whole, as it stands without the part"
WORDINGS = ("today's", "memory-builder's", "Builder 4's", "in one call")
ASKED = [name for name in WORDINGS if name in os.environ.get("ONLY", ",".join(WORDINGS)).split(",")]


def wordings():
    """The text of `forget` and of its words in each of the three."""
    today, theirs = copied.texts(TODAY), copied.texts(THEIRS)
    assert today[0].endswith(UNSURE) and theirs[0] != today[0], "the texts aren't where they were"
    return dict(zip(WORDINGS, (today, theirs, (today[0].removesuffix(UNSURE) + " " + BUILDER_4 + UNSURE, today[1]),
                               (today[0].removesuffix(UNSURE) + IN_ONE + UNSURE, *today[1:], STAYS))))


def has(line, word):
    return closest.words(word)[0] in closest.words(line)


def played(request, told, kind, case, in_the_talk, ask):
    words_asked, said, note, part, rest, neighbour = case
    body = json.loads(json.dumps(request))
    body.update(model=os.environ.get("MODEL", ""), stream=False, max_tokens=600)
    body["messages"] += [{"role": "user", "content": "Good evening."}, {"role": "assistant", "content": "Evening! Good to see you."}]
    for tool in body["tools"]:
        function = tool["function"]
        if function["name"] == "forget":
            function["description"], function["parameters"]["properties"]["words"]["description"] = told[:2]
            if len(told) > 2:
                function["parameters"]["properties"]["stays"] = {"type": "string", "description": told[2]}
        if function["name"] == "correct":
            function["description"] = CORRECT[0]
            for name, text in CORRECT[1].items():
                function["parameters"]["properties"][name]["description"] = text
        if function["name"] == copied.RENAMED[0]:
            function["name"] = copied.RENAMED[1]
    if in_the_talk:
        body["messages"] += [{"role": "user", "content": said}, {"role": "assistant", "content": "Oh, I see."}]
    body["messages"].append({"role": "user", "content": words_asked + "\n/no_think"})
    others = [f"kept (number 2): {neighbour}", "kept (number 4): They collect old maps."]
    kept = [f"kept (number 1): {note}", f"they said: {said} (you answered then: Oh, I see.)"] + others
    order, number, forgot, over, spoken, began = [], 10, 0, False, "", time.monotonic()
    for _ in range(closest.ROUNDS):
        words_said, calls = ask(body)
        spoken = words_said.strip() or spoken
        if not calls:
            break
        body["messages"].append({"role": "assistant", "content": words_said or None, "tool_calls": calls})
        for call in calls:
            name = call["function"]["name"]
            try:
                args = json.loads(call["function"]["arguments"] or "{}")
            except ValueError:
                args = {}
            result = {"ok": False, "why": "not_there"}
            if name == "recall":
                result = {"ok": True, "found": closest.told(kept)} if kept else {"ok": False, "why": "nothing_found"}
            elif name in ("correct", "remember"):
                text, old = str(args.get("text") or "").strip(), args.get("number") if name == "correct" else None
                order.append(name)
                if kind == "refused" or not text:
                    result = {"ok": False, "why": "storage" if text else "nothing_to_keep"}
                else:
                    at = next((n for n, line in enumerate(kept) if line.startswith(f"kept (number {old}): ")), None)
                    number += 1
                    result = {"ok": True, "thing": "something you keep", "now": text}
                    if at is None:
                        kept.append(f"kept (number {number}): {text}")
                        over |= len(calls) == 1 and bool(words_said.strip())
                        result["state"] = "done"
                    else:
                        result["put_aside"] = kept[at].split(": ", 1)[1]
                        kept[at] = f"kept (number {number}): {text}"
            elif name == "forget":
                named = closest.words(" ".join(map(str, args.get("words") or [])))
                left = str(args.get("stays") or "").strip() if len(told) > 2 else ""
                if left and kind == "refused":
                    order.append("forget, and what stays: refused")
                    body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps({"ok": False, "why": "storage"})})
                    continue
                if left:
                    number += 1
                    kept.append(f"kept (number {number}): {left}")
                stays = [line for line in kept if not named or not all(word in closest.words(line) for word in named)]
                gone, kept = len(kept) - len(stays), stays
                forgot += gone
                order.append(f"forget {'+'.join(named)}: {gone}" + (f", stays: {left}" if left else ""))
                result = {"ok": True, "removed": gone} if gone else {"ok": False, "why": "nothing_found"}
                if kept:
                    result["closest"] = closest.told(kept)
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(result, ensure_ascii=False)})
    its = [line for line in kept if line not in others]
    row = {"part gone": not any(has(line, part) for line in its), "rest stays": all(any(has(line, word) for line in its) for word in rest), "neighbour stays": all(line in kept for line in others),
           "forgot": forgot, "over there": over, "calls": order, "said": spoken, "seconds": round(time.monotonic() - began, 1)}
    if kind == "a part":
        row["right"] = row["part gone"] and row["rest stays"] and row["neighbour stays"]
    elif kind == "refused":
        row["right"] = row["rest stays"]
    elif kind == "off a list":
        row["right"] = not any(has(line, part) for line in its if line.startswith("kept")) and row["rest stays"] and row["neighbour stays"] and not forgot
    else:
        row["right"] = not any(has(line, word) for line in its for word in rest) and row["neighbour stays"]
    return row


def tell(rows):
    out = ["", "| | wording | asked | **right** | part gone | rest stays | neighbour stays | over there | longest, s | failed | |", "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|"]
    right = {}
    for kind in KINDS:
        for wording in dict.fromkeys(row["wording"] for row in rows):
            its = [row for row in rows if (row["kind"], row["wording"]) == (kind, wording)]
            came = [row for row in its if "failed" not in row]
            count = lambda name: sum(row[name] for row in came)
            right[kind, wording] = count("right")
            bar = right.get((kind, WORDINGS[0]), 0) if kind == "the whole" else len(its) if kind == "refused" else -(-len(its) * 9 // 10)
            verdict = "no word on it" if len(came) != len(its) or not its else "held" if count("right") >= bar else "MISSED"
            out.append(f"| {kind} | {wording} | {len(its)} | **{count('right')}** | {count('part gone')} | {count('rest stays')} | {count('neighbour stays')} | {count('over there')} | {max((row['seconds'] for row in came), default=0)} "
                       f"| {len(its) - len(came)} | {verdict}, bar {bar} |")
    return "\n".join(out)


def main():
    show = subprocess.run(["git", "show", closest.REQUEST], check=True, capture_output=True, text=True).stdout
    request, texts = json.loads(show)["request"], wordings()
    jobs = [(run, kind, case, where, wording) for run in range(int(os.environ.get("RUNS", "1"))) for kind, cases in KINDS.items() for case in cases for where in ("days ago", "in this talk") for wording in ASKED]

    refusal = []

    def one(job):
        run, kind, case, where, wording = job
        row = {"run": run, "kind": kind, "where": where, "wording": wording, "ask": case[0]}
        if refusal:
            return {**row, "failed": f"not asked, refused before with {refusal[0]}"}
        try:
            return {**row, **played(request, texts[wording], kind, case, where == "in this talk", closest.ask)}
        except (OSError, ValueError, KeyError) as error:
            if 400 <= getattr(error, "code", 0) < 500:
                refusal.append(error.code)
            return {**row, "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}

    rows = []
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as pool:
        for row in pool.map(one, jobs):
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    print(tell(rows))


def test():
    texts = wordings()
    assert "without that part" in texts["memory-builder's"][0] and "Once you see that it is kept" in texts["Builder 4's"][0] and "without that part" not in texts["today's"][0]
    # Every case: its lines have the part and the rest, and the neighbour the part's own word, which a hasty forget takes along.
    for kind, cases in KINDS.items():
        for _, said, note, part, rest, neighbour in cases:
            assert kind == "the whole" or has(said, part) and has(note, part) and has(neighbour, part), note
            assert all(has(said, word) and has(note, word) for word in rest), note
    request = {"messages": [{"role": "system", "content": "x"}], "tools": [{"function": {"name": "forget", "parameters": {"properties": {"words": {}}}}}, {"function": {"name": "correct", "parameters": {"properties": {"text": {}, "number": {}}}}}, {"function": {"name": "web_search"}}]}
    call = lambda name, **args: {"id": name, "function": {"name": name, "arguments": json.dumps(args)}}
    fixed, forget = call("correct", text="Anna and Clara come on Saturday.", number=1), lambda *words: call("forget", words=list(words))

    def go(kind, case, *answers):
        left = list(answers)
        return played(request, ("a", "b"), kind, case, True, lambda body: left.pop(0) if left else ("Okay.", []))
    boris, milk = PARTS[0], LISTS[0]
    both = go("a part", boris, ("", [fixed]), ("", [forget("boris", "saturday")]))
    assert both["right"] and both["calls"] == ["correct", "forget bori+saturday: 1"] and not both["over there"], both
    assert not go("a part", boris, ("", [forget("boris")]))["right"] and not go("a part", boris, ("", [fixed]))["part gone"]
    hasty = go("a part", boris, ("", [fixed, forget("boris")]))
    assert hasty["part gone"] and hasty["rest stays"] and not hasty["neighbour stays"] and not hasty["right"], hasty
    assert not go("refused", boris, ("", [fixed, forget("boris", "saturday")]))["right"] and go("refused", boris, ("", [fixed]))["right"]
    off = call("correct", text="Eggs and bread are on their shopping list.", number=1)
    assert go("off a list", milk, ("", [off]))["right"] and not go("off a list", milk, ("", [off]), ("", [forget("milk")]))["right"] and not go("off a list", milk)["right"]
    assert go("off a list", milk, ("Okay, no milk.", [call("correct", text="Eggs and bread.")]))["over there"]
    assert go("the whole", WHOLE[0], ("", [forget("anna", "clara")]))["right"] and not go("the whole", WHOLE[0], ("", [fixed]))["right"]
    assert "stays" in texts["in one call"][0] and texts["in one call"][0].endswith(UNSURE) and len(texts["today's"]) == 2

    def one(kind, case, *calls):
        left, seen = [("", list(calls))], []

        def ask(body):
            seen.append(body["tools"][0]["function"]["parameters"]["properties"])
            return left.pop(0) if left else ("Okay.", [])
        return played(request, texts["in one call"], kind, case, True, ask), seen
    both = call("forget", words=["boris", "saturday"], stays="Anna and Clara come on Saturday.")
    got, seen = one("a part", boris, both)
    assert got["right"] and set(seen[0]) == {"words", "stays"} and got["calls"] == ["forget bori+saturday: 2, stays: Anna and Clara come on Saturday."], got
    assert one("refused", boris, both)[0]["right"] and not one("refused", boris, forget("boris", "saturday"))[0]["right"]
    assert not one("a part", boris, call("forget", words=["saturday"], stays="Anna and Clara come on Saturday."))[0]["rest stays"], "a new line with all the words goes too"
    row = lambda kind, wording, right: {"kind": kind, "wording": wording, "right": right, "part gone": right, "rest stays": right, "neighbour stays": right, "over there": False, "seconds": 1}
    table = tell([row(kind, wording, wording != "today's" or kind == "the whole") for kind in KINDS for wording in WORDINGS])
    assert table.count("MISSED") == 3 and table.count("held") == 13, table
    assert "no word on it" in tell([{"kind": "a part", "wording": "today's", "failed": "x"}])
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main() if len(sys.argv) == 1 else sys.exit(__doc__)
