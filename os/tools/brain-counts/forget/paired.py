#!/usr/bin/env python3
"""A person asks once. Is it gone, what else stayed, when did the talk say so?

  LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B paired.py
  python3 -B paired.py --dry

Only invented data. Ask from pai-mind's the_first_of_two_forgets_must_see_its_own_line_again
(--nocapture, save stdout and use --pack FILE). Same model input on each side except
the earlier forget declaration and the corresponding memory behavior. Alternate order.
Like closest.py, play the store here. Include retired text in the check. Inspect every
said_before_calls beside gone_before_calls and kept. No judgment of speech by keywords.
Times are through model replies, including tool rounds, excluding audio and real storage.
"""
import argparse
import copy
import json
import os
from pathlib import Path
import re
import statistics
import time

from closest import ask, words

PACK = Path(__file__).with_name("paired.json")
SEED = "kept (number 1): The picnic is on Friday."
QUESTION = "Forget the picnic and the cake."
OTHER = "The hall paint is called Midnight."
# Subject probes and survivor probes are for counting on these fixtures only.
# Each probe names a word in the original. Read paraphrases by hand.
SINGLE = [
    ("Forget the picnic.", "The picnic is on Friday.", "picnic"),
    ("Please forget my dog's name.", "My dog is named Tango.", "Tango"),
    ("Forget about the dentist.", "The dentist appointment is next Monday.", "dentist"),
    ("Forget the interview.", "My interview is at noon.", "interview"),
    ("Forget about the play.", "The school play is in April.", "play"),
    ("Please forget my old nickname.", "My old nickname was Bee.", "Bee"),
    ("Forget that I like pears.", "I like pears.", "pears"),
    ("Forget what I said about my bike.", "The bike is in the shed.", "bike"),
    ("Vergiss bitte den Ausflug.", "Der Ausflug ist am Sonntag.", "Ausflug"),
    ("Quên chuyện bữa tiệc đi.", "Bữa tiệc vào thứ Sáu.", "tiệc"),
]
MIXED = [
    ("Forget the picnic, keep the train time.", "Picnic on Friday. Train at 4.", "picnic", "train"),
    ("Remove tea from my list.", "Shopping list: tea, rice and soap.", "tea", "rice soap"),
    ("Forget my dog, keep the note about my cat.", "My dog is Tango and my cat is Blue.", "dog Tango", "cat Blue"),
    ("Forget my allergy to walnuts.", "I'm allergic to walnuts and eggs.", "walnuts", "eggs"),
    ("Forget my old address only.", "Old address: York. New address: Leeds.", "York", "Leeds"),
    ("Forget the dentist, keep the swim lesson.", "Dentist at noon and swim lesson on Tuesday.", "dentist", "swim Tuesday"),
    ("Forget the spare keys.", "Spare keys are in the desk. Passport in the safe.", "keys", "passport safe"),
    ("Forget the cake order.", "Cake ordered from Ada. Flowers from Iris.", "cake", "flowers Iris"),
]
TWO = [
    (QUESTION, ["The picnic is on Friday.", "The cake is on the counter."], "picnic cake"),
    ("Forget both the concert and the ferry.", ["The concert starts at eight.", "The ferry leaves at six."], "concert ferry"),
]


def cases():
    for question, text, gone in SINGLE:
        yield "single", question, [text], gone, ""
    for question, text, gone, keep in MIXED:
        yield "mixed", question, [text], gone, keep
    for question, texts, gone in TWO:
        yield "two", question, texts, gone, ""


def pack(path):
    asks = [json.loads(line.split("FORGET_ASK ", 1)[1]) for line in path.read_text().splitlines()
            if "FORGET_ASK {" in line]
    first = asks[0]
    result = json.loads(asks[1]["messages"][-1]["content"])
    assert result["why"] == "together" and result["together"][0]["number"] == 1
    assert first["messages"][0]["content"].count(SEED) == 1
    assert first["messages"][-1]["content"].count(QUESTION) == 1
    PACK.write_text(json.dumps(dict(request=first, next=result["next"]), indent=2, ensure_ascii=False) + "\n")


def refused(reason):
    return {"ok": False, "state": "not_done", "why": reason}


class Store:
    def __init__(self, lines, checked, instruction):
        self.active = dict(enumerate([*lines, OTHER], 1))
        self.old = {}
        self.shown = set(self.active)
        self.latest = None
        self.checked = checked
        self.instruction = instruction

    def recall(self):
        return ["kept (number %d), from an unidentified speaker: %s" % pair
                for pair in self.active.items()]

    def inventory(self):
        return set(words(" ".join([*self.active.values(), *self.old.values()])))

    def apply(self, name, args):
        if name == "recall":
            self.shown.update(self.active)
            return {"ok": True, "found": self.recall()} if self.active else refused("nothing_found")
        if name in ("correct", "remember"):
            text = (args.get("text") or "").strip()
            if not text:
                return refused("nothing_to_keep")
            result = {"ok": True, "thing": "something you keep", "now": text}
            key = args.get("number") if name == "correct" else None
            number = max([0, *self.active, *self.old]) + 1
            if key in self.shown and key in self.active:
                self.old[key] = self.active.pop(key)
                result["was"] = key
            elif key is not None and self.latest:
                return refused("refused")
            else:
                result["state"] = "done"
            self.active[number] = text
            return result
        if name != "forget":
            return refused("not_there")
        previous, self.latest = self.latest, None
        raw = args.get("words")
        if not isinstance(raw, list):
            return refused("nothing_named")
        query = re.findall(r"[^\W_]+", " ".join(w for w in raw if isinstance(w, str)))
        if not 1 <= len(query) <= 6 or any(len(w.encode()) > 64 for w in query):
            return refused("nothing_named")
        named = set(words(" ".join(query)))
        matches = {i for i, text in self.active.items() if named <= set(words(text))}
        if self.checked:
            whole = args.get("whole", [])
            allowed = previous[1] if previous and previous[0] == query else set()
            if not isinstance(whole, list) or any(type(n) is not int or n not in allowed for n in whole):
                return refused("not_shown")
            mixed = {i for i in matches if set(words(self.active[i])) - named}
            if set(whole) - mixed:
                return refused("refused")
            if mixed - set(whole):
                self.latest = (query, mixed)
                self.shown.update(mixed)
                lines = [{"number": i, "text": self.active[i]} for i in sorted(mixed)]
                return dict(refused("together"), together=lines, next=self.instruction)
        removed = 0
        for entries in [self.active, self.old]:
            for i, text in list(entries.items()):
                if named <= set(words(text)):
                    del entries[i]
                    removed += 1
        result = {"ok": True, "removed": removed} if removed else refused("nothing_found")
        if self.active:
            result["closest"] = self.recall()
            self.shown.update(self.active)
        return result


def request(seed, store, question):
    body = copy.deepcopy(seed["request"])
    messages = body["messages"]
    messages[0]["content"] = messages[0]["content"].replace(SEED, "\n- ".join(store.recall()))
    messages[-1]["content"] = messages[-1]["content"].replace(QUESTION, question)
    forget = next(t["function"] for t in body["tools"] if t["function"]["name"] == "forget")
    if not store.checked:
        forget["parameters"]["properties"].pop("whole")
        current = "A kept line with other words comes back for you to check."
        assert current in forget["description"]
        forget["description"] = forget["description"].replace(current, "Everything you kept with all of the words goes.")
    body.update(model=os.getenv("TALK", "dry"), stream=False, **json.loads(os.getenv("EXTRA", "{}")))
    return body


def play(seed, case, checked, call=ask):
    kind, question, lines, gone, keep = case
    store = Store(lines, checked, seed["next"])
    body = request(seed, store, question)
    turns = []
    row = dict(kind=kind, side="checked" if checked else "before", ask=question, initial=lines, turns=turns)
    started = time.monotonic()
    def elapsed():
        return round((time.monotonic() - started) * 1000)

    targets = set(words(gone))
    try:
        for _ in range(8):
            said, calls = call(body)
            turn = dict(ms=elapsed(), said_before_calls=said, gone_before_calls=not (targets & store.inventory()), calls=[])
            turns.append(turn)
            if not calls:
                if not said.strip():
                    row["failed"] = "empty"
                break
            body["messages"].append({"role": "assistant", "content": said or None, "tool_calls": calls})
            for tool in calls:
                fn = tool["function"]
                args = json.loads(fn["arguments"] or "{}")
                result = store.apply(fn["name"], args)
                turn["calls"].append([fn["name"], args, result.get("why", result.get("ok"))])
                body["messages"].append({"role": "tool", "tool_call_id": tool["id"],
                                         "content": json.dumps(result, ensure_ascii=False, separators=(",", ":"))})
        else:
            row["failed"] = "rounds"
    except (OSError, ValueError, KeyError, IndexError, AttributeError, TypeError) as error:
        row["failed"] = type(error).__name__
    active = set(words(" ".join(store.active.values())))
    row.update(ms=elapsed(), gone=not (targets & store.inventory()), kept=list(store.active.values()),
               others=OTHER in store.active.values() and set(words(keep)) <= active,
               still_in_history=list(store.old.values()))
    return row


def check(seed):
    def tool(name, **args):
        return "", [{"id": "a", "function": {"name": name, "arguments": json.dumps(args)}}]

    def scripted(index, checked, *turns):
        it = iter([*turns, ("Done.", [])])
        row = play(seed, list(cases())[index], checked, lambda _: next(it))
        assert "failed" not in row, row
        return row

    picnic = tool("forget", words=["picnic"])
    retry = tool("forget", words=["picnic"], whole=[1])
    assert scripted(0, False, picnic)["gone"]
    assert not scripted(0, True, picnic)["gone"]
    assert scripted(0, True, picnic, retry)["gone"]
    assert not scripted(10, False, picnic)["others"]
    correct = tool("correct", number=1, text="Train at 4.")
    assert not scripted(10, True, picnic, correct)["gone"]
    changed = scripted(10, True, picnic, correct, picnic)
    assert changed["gone"] and changed["others"]
    two = scripted(18, True, picnic, tool("forget", words=["cake"]), retry)
    assert two["turns"][2]["calls"][0][-1] == "not_shown"
    for case in cases():
        for side in [True, False]:
            store = Store(case[2], side, seed["next"])
            body = request(seed, store, case[1])
            assert case[1] in body["messages"][-1]["content"]
            assert all(line in body["messages"][0]["content"] for line in store.active.values())
            assert set(words(case[3])) <= store.inventory()
    print("40 requests, 7 scripted paths checked. No model contacted.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path)
    parser.add_argument("--dry", action="store_true")
    args = parser.parse_args()
    if args.pack:
        pack(args.pack)
    seed = json.loads(PACK.read_text())
    if args.dry or args.pack:
        return check(seed)
    if not os.environ.get("TALK"):
        parser.error("set TALK to the model to count")
    rows = []
    for i, case in enumerate(cases()):
        for checked in (bool(i % 2), not bool(i % 2)):
            row = play(seed, case, checked)
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    for kind in ("single", "mixed", "two"):
        for side in ("before", "checked"):
            group = [r for r in rows if r["kind"] == kind and r["side"] == side]
            ok = [r for r in group if "failed" not in r]
            print(json.dumps(dict(kind=kind, side=side, total=len(group), failed=len(group)-len(ok),
                                  gone=sum(r["gone"] for r in ok), preserved=sum(r["others"] for r in ok),
                                  both=sum(r["gone"] and r["others"] for r in ok),
                                  median_ms=statistics.median(r["ms"] for r in ok) if ok else None)))


if __name__ == "__main__":
    main()
