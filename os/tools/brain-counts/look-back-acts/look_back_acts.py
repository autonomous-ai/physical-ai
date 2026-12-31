#!/usr/bin/env python3
"""Behind an answer that somebody counts on, how often does the look back (`undone.rs`) call an act, and had they asked for it? (pull request #13287: such an act is to be made from now on, and no longer thrown away)

    python3 -B -I look_back_acts.py RECORD [RECORD ...]      # no model; a lamp's own day records, seconds for a day
    python3 -B -I look_back_acts.py --test

The record has each round of the talk as it was asked and what was answered, a call that was thrown away afterwards among them. So the talk's own model on real lines says it, and nobody has to be asked.
**It prints numbers and the act's name, no word that anybody said:**
- how many answers there were, how many had a look back, and in how many of those the first answer had called an act itself
- each look back that called an act: which · whether their line names it · whether the lamp had marked it beside its words already, `[nod]`: `pai-act` makes that one, and the look back isn't told of it (`undone::fact` goes by what was called), so it would be made twice ·
  whether the first answer had called one · whether it had said a word
One that nobody named is not yet one of the lamp's own idea ("tell me no without words" is a shake of the head): a person on that Mac reads those."""
import collections
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

LOOK = "If there is nothing to do, answer: nothing."


def rows(folder):
    # Packed as it is written, or not.
    for file in with_me.once(pathlib.Path(folder).rglob("day.*.jsonl*")):
        for line in with_me.lines(file):
            if b'"talker"' in line:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue


def words_of(content):
    if isinstance(content, list):
        return " ".join(one.get("text") or "" for one in content if isinstance(one, dict))
    return content if isinstance(content, str) else ""


def plain(text):
    return re.sub(r"\[[^\]]*\]", "", text).strip()


def counted(all_rows):
    """({what: how many}, [one dict for each look back that called an act])"""
    turns = collections.defaultdict(dict)
    for row in all_rows:
        if row.get("what") in ("asked", "answered"):
            turns[row["id"]][row["what"], (row.get("facts") or {}).get("round") or 0] = row.get("words") or {}
    sums, found = collections.Counter(), []
    for turn in turns.values():
        sums["answers"] += 1
        line, said, called, looked = None, "", [], False
        for at in sorted({at for _, at in turn}):
            messages = turn.get(("asked", at), {}).get("messages") or []
            last = words_of(messages[-1].get("content")) if messages else ""
            line = last if line is None else line
            answered = turn.get(("answered", at), {})
            names = [(one.get("name"), (one.get("args") or {}).get("name") if isinstance(one.get("args"), dict) else None) for one in answered.get("calls") or []]
            if last.rstrip().endswith(LOOK):
                if not looked:
                    sums["with a look back"] += 1
                    sums["of those the first answer had called an act"] += any(name == "act" for name, _ in called)
                looked = True
                for name, act in names:
                    if name == "act":
                        named = str(act or "").replace("_", " ").lower()
                        found.append({"act": act, "their line names it": bool(named) and named in line.lower(), "it was made by its own mark": bool(named) and f"[{named}" in said.lower().replace("_", " "),
                                      "one was called before": any(before == "act" for before, _ in called), "it had said a word": bool(plain(said))})
            else:
                said += answered.get("text") or ""
            called += names
    return sums, found


def test():
    def turn(name, line, *rounds):
        out = []
        for at, (look, text, calls) in enumerate(rounds, 1):
            out.append({"by": "talker", "id": name, "what": "asked", "facts": {"round": at}, "words": {"messages": [{"role": "user", "content": f"What you have done: nothing. {LOOK}" if look else line}]}})
            out.append({"by": "talker", "id": name, "what": "answered", "facts": {"round": at}, "words": {"text": text, "calls": [{"name": one, "args": {"name": act}} for one, act in calls]}})
        return out
    nod = [("act", "nod")]
    sums, found = counted([*turn("a", "Please nod once.", (False, "[feel calm] [nod]", []), (True, "", nod)), *turn("b", "Dance!", (False, "Here I go!", [("act", "dance")]), (True, "", [("act", "dance")])),
                           *turn("c", "I like your colour.", (False, "Aw, thank you.", []), (True, "nothing", nod)), *turn("d", "What time is it?", (False, "Ten.", [])), *turn("e", "Warmer.", (False, "There.", []), (True, "", [("light", None)]))])
    assert dict(sums) == {"answers": 5, "with a look back": 4, "of those the first answer had called an act": 1}, sums
    assert [tuple(one.values()) for one in found] == [("nod", True, True, False, False), ("dance", True, False, True, True), ("nod", False, False, False, True)], found
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    every, all_ = collections.Counter(), []
    for folder in sys.argv[1:]:
        sums, found = counted(rows(folder))
        every += sums
        all_ += found
    print(" · ".join(f"{what}: {n}" for what, n in every.items()))
    for one in all_:
        print(json.dumps(one, ensure_ascii=False))
    if not every["answers"]:
        sys.exit("no answer in these records")
    looks = every["with a look back"]
    own = sum(not (one["their line names it"] or one["it was made by its own mark"]) for one in all_)
    print(f"\nan act in {len(all_)} looks behind {looks} answers · named by nobody: {own} · marked beside its words already, so made twice: {sum(one['it was made by its own mark'] for one in all_)} · behind one the first answer had called: {sum(one['one was called before'] for one in all_)} of {every['of those the first answer had called an act']}")


if __name__ == "__main__":
    main()
