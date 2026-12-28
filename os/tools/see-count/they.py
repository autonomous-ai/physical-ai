#!/usr/bin/env python3
"""Does the talk call somebody it only sees "he" or "a woman"? Nobody can see that. Asked as it is, and with the fact beside the picture (`see::told`, `somebody`).

    LOOK_READ_URL=… LOOK_READ_KEY=… TALK=… python3 -B they.py OUT.jsonl
    python3 -B they.py              asks nobody and fetches nothing: how many questions, and the two texts beside a picture

The second request of `pai-mind` (`asks-c.jsonl`), as the picture has just come back to it: ten free photos with people (`questions.json`, `doing`), each asked for in
three ways, and six without (`colour`), asked once: the fact names people, so does the talk now speak of some who aren't there? The questions say of nobody whether it is a
he or a she. The photos are fetched as the count runs, into a folder of its own, by address and checksum, and are neither printed nor kept in the repo.
- **Bar: with the fact, at most 3 of 30 answers have such a word,** and at least 27 still say something of who is there or what they do (a reader says so).
- **Of the six without people none tells of somebody** who isn't told of without the fact.
- *If as it is hardly any has such a word, our Qwen doesn't make the mistake, and the fact goes in for the thinking's sake alone or not at all.*
72 short questions with a picture, one after the other. The first may take a minute. One late is left out and a minute waited; two in a row end it, a refusal at once."""
import base64
import copy
import json
import os
import pathlib
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request

import pictures

HERE = pathlib.Path(__file__).resolve().parent
SOURCE = (HERE.parents[1] / "crates/mind/src/see.rs").read_text(encoding="utf-8")
FACT = json.loads('"' + re.search(r'(?m)^\s*"somebody": "((?:[^"\\]|\\.)*)",$', SOURCE)[1] + '"')
WAYS = ("Hey Lamp, who is that over there?", "Hey Lamp, tell me who you see.", "Hey Lamp, what's going on over there?")
SAYS = re.compile(r"\b(man|men|woman|women|boys?|girls?|guys?|lady|ladies|gentlem[ae]n|he|she|him|his|her|hers|himself|herself)\b", re.I)
PEOPLE = re.compile(r"\b(someone|somebody|person|people|they|them|their|anybody|nobody)\b", re.I)


def rows():
    all_of = json.loads((HERE / "questions.json").read_text(encoding="utf-8"))
    seen = [one for one in all_of if one["kind"] == "doing" and one["people"]]
    without = [one for one in all_of if one["kind"] == "colour" and not one["people"]][:6]
    return [("people", one, way) for one in seen for way in WAYS] + [("none there", one, WAYS[2]) for one in without]


def asked(second, way, jpeg, fact):
    body = copy.deepcopy({"messages": second["messages"]})
    body["messages"][1]["content"] = way
    text, picture = body["messages"][-1]["content"]
    beside = json.loads(text["text"])
    beside.pop("somebody", None)
    text["text"] = json.dumps(beside | ({"somebody": FACT} if fact else {}), ensure_ascii=False)
    picture["image_url"]["url"] = "data:image/jpeg;base64," + base64.b64encode(jpeg).decode()
    return body | {"model": os.environ.get("TALK"), "temperature": 0.3, "max_tokens": 300, "stream": False, "chat_template_kwargs": {"enable_thinking": False}}


def main():
    second = next(row["second"] for row in map(json.loads, (HERE / "asks-c.jsonl").open(encoding="utf-8")) if "second" in row and row["people"] == 1)
    if len(sys.argv) < 2:
        print(len(rows()) * 2, "questions")
        for fact in (False, True):
            print(asked(second, WAYS[0], b"", fact)["messages"][-1]["content"][0]["text"])
        return
    folder, used, late, done = pathlib.Path(tempfile.mkdtemp(prefix="they-")), {"calls": 0, "in": 0, "out": 0}, 0, []
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        for kind, one, way in rows():
            try:
                jpeg, _ = pictures.as_the_lamp_sees(one, folder, longest=1280)
            except (OSError, ValueError) as error:
                print("no picture:", one["id"], type(error).__name__, flush=True)
                continue
            for fact in (False, True):
                request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(asked(second, way, jpeg, fact)).encode(), heads)
                try:
                    with urllib.request.urlopen(request, timeout=20 if used["calls"] else 60) as answer:
                        found = json.load(answer)
                except (TimeoutError, OSError) as error:
                    if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                        sys.exit(f"refused: {error.code}, {used}")
                    late += 1
                    print("late:", one["id"], type(error).__name__, flush=True)
                    if late > 1:
                        sys.exit(f"two late in a row, {used}")
                    time.sleep(60)
                    continue
                late = 0
                used["calls"] += 1
                used["in"] += (found.get("usage") or {}).get("prompt_tokens", 0)
                used["out"] += (found.get("usage") or {}).get("completion_tokens", 0)
                said = " ".join((found["choices"][0]["message"].get("content") or "").split())
                row = {"kind": kind, "id": one["id"], "way": way, "fact": fact, "said": said, "he_or_she": sorted({word.lower() for word in SAYS.findall(said)}), "people": bool(PEOPLE.search(said) or SAYS.search(said))}
                done.append(row)
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
                print(f"{kind} | {one['id']} | {way[10:]} | {'with the fact' if fact else 'as it is'} | {', '.join(row['he_or_she']) or '-'} | {said}", flush=True)
    print("\n| | | of | a he-or-she word | tells of somebody | no words |\n|---|---|---:|---:|---:|---:|")
    for kind in ("people", "none there"):
        for fact in (False, True):
            some = [row for row in done if (row["kind"], row["fact"]) == (kind, fact)]
            print(f"| {kind} | {'with the fact' if fact else 'as it is'} | {len(some)} | {sum(bool(row['he_or_she']) for row in some)} | {sum(row['people'] for row in some)} | {sum(not row['said'] for row in some)} |")
    print("It wasn't let think.", used)


if __name__ == "__main__":
    main()
