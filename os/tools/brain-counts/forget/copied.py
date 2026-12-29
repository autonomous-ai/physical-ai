#!/usr/bin/env python3
"""Told to copy a forget's words from the line they were told it in (#13161): does more of it go, and does its neighbour stay?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… [RUNS=3] [AT_ONCE=6] python3 -B copied.py BEFORE AFTER
    python3 -B copied.py --test

BEFORE and AFTER are git revisions: the text of `forget` and that of its `words` are each one's own. The rest is `closest.py`'s: the request `pai-mind` really sends, memory played
here (a line goes when it has every word asked), and what is left told as `closest` after each forget. Here each case has a *neighbour*, about the same person or thing, that has to stay.
Each case is played twice: told days ago, so that only memory has it; and told a moment ago in this very talk, so that the line stands in front of it.
On our own model `web_search` goes by another name and `/no_think` stands behind what they say, as `pai-mind` sends it there. Every line is invented.

Set before any run: after, all of it is gone in more cases than before, and the neighbour stays in no fewer (one fewer is chance)."""
import concurrent.futures
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import closest

# What they ask, how they had said it, what was kept of it in the lamp's own words, and the neighbour.
CASES = [
    ("Forget that my son fell off the roof.", "My son fell off the roof last week.", "Their son fell off the roof.", "Their son has his birthday on the 3rd of May."),
    ("Forget about my son's fall.", "My son fell off the roof last week.", "Their son fell off the roof.", "Their son plays the drums."),
    ("Forget about my swimming.", "I swim every Tuesday before work.", "They swim on Tuesdays before work.", "They work from home on Fridays."),
    ("Forget where the fire extinguisher is.", "The fire extinguisher is behind the kitchen door.", "The fire extinguisher is behind the kitchen door.", "The kitchen light is broken."),
    ("Forget about my weaving.", "I bought a loom, I'm learning to weave.", "They bought a loom and learn to weave.", "They bought a new kettle."),
    ("Forget my sister's wedding.", "My sister's wedding is on Saturday.", "Their sister marries on Saturday.", "Their sister lives in Oslo."),
    ("Forget what I said about my allergy.", "I'm allergic to nuts, so no walnut cake.", "They are allergic to nuts.", "They like carrot cake."),
    ("Forget that I'm seeing the dentist.", "I'm at the dentist's on Thursday, he's pulling a tooth.", "They have a tooth pulled on Thursday.", "They meet Anna on Thursday."),
    ("Forget the thing about my knee.", "I hurt my knee skiing in January.", "They hurt their knee when skiing.", "They go skiing in Austria every January."),
    ("Forget my new job.", "I start at the library on Monday, as a clerk.", "They begin to work at the library on Monday.", "They return their library books on Mondays."),
]
RENAMED = ("web_search", "look_up_web")


def texts(revision, show=None):
    """The text of `forget` and of its `words` in one revision."""
    show = show or subprocess.run(["git", "show", f"{revision}:{closest.SOURCE}"], check=True, capture_output=True, text=True).stdout
    its = re.search(r'\n\s*FORGET,\n\s*"((?:[^"\\]|\\.)*)",\s*json!\((.*?)"required"', show, re.S)
    of_words = re.search(r'"description":\s*(?:"((?:[^"\\]|\\.)*)"|([A-Z_]+))', its.group(2), re.S)
    if of_words.group(2):
        of_words = re.search(rf'const {of_words.group(2)}: &str =\s*"((?:[^"\\]|\\.)*)"', show, re.S)
    plain = lambda text: re.sub(r"\\\n\s*", "", text).replace('\\"', '"')
    return plain(its.group(1)), plain(of_words.group(1))


def played(request, told, case, in_the_talk, ask):
    words_asked, said, note, neighbour = case
    body = json.loads(json.dumps(request))
    body.update(model=os.environ.get("MODEL", ""), stream=False)
    for tool in body["tools"]:
        function = tool["function"]
        if function["name"] == "forget":
            function["description"], function["parameters"]["properties"]["words"]["description"] = told
        if function["name"] == RENAMED[0]:
            function["name"] = RENAMED[1]
    if in_the_talk:
        body["messages"] += [{"role": "user", "content": said}, {"role": "assistant", "content": "Oh, I see."}]
    body["messages"].append({"role": "user", "content": words_asked + "\n/no_think"})
    about = [f"kept (number 1): {note}", f"they said: {said} (you answered then: Oh, I see.)"]
    others = [f"kept (number 2): {neighbour}", closest.TEA]
    kept, called, began = about + others, [], time.monotonic()
    for _ in range(closest.ROUNDS):
        words_said, calls = ask(body)
        if not calls:
            break
        body["messages"].append({"role": "assistant", "content": words_said or None, "tool_calls": calls})
        for call in calls:
            try:
                args = json.loads(call["function"]["arguments"] or "{}")
            except ValueError:
                args = {}
            result = {"ok": False, "why": "not_there"}
            if call["function"]["name"] == "recall":
                result = {"ok": True, "found": closest.told(kept)} if kept else {"ok": False, "why": "nothing_found"}
            if call["function"]["name"] == "forget":
                named = closest.words(" ".join(map(str, args.get("words") or [])))
                stays = [line for line in kept if not named or not all(word in closest.words(line) for word in named)]
                gone, kept = len(kept) - len(stays), stays
                called.append(f"{'+'.join(named)}: {gone}")
                result = {"ok": True, "removed": gone} if gone else {"ok": False, "why": "nothing_found"}
                if kept:
                    result["closest"] = closest.told(kept)
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(result, ensure_ascii=False)})
    return {"gone": not any(line in kept for line in about), "some": any(line not in kept for line in about), "stays": all(line in kept for line in others), "forgets": called,
            "seconds": round(time.monotonic() - began, 1)}


def tell(rows):
    out = ["", "| told | side | asked | **all of it gone** | only a part gone | **the neighbour stays** | forgets each | longest, s | failed |", "|---|---|---:|---:|---:|---:|---:|---:|---:|"]
    sums = {}
    for where in ("days ago", "in this talk", "both"):
        for side in ("before", "after"):
            its = [row for row in rows if row["side"] == side and where in (row["where"], "both")]
            came = [row for row in its if "failed" not in row]
            gone, stays = sum(row["gone"] for row in came), sum(row["stays"] for row in came)
            sums[where, side] = (gone, stays, len(came))
            out.append(f"| {where} | {side} | {len(its)} | {gone} | {sum(row['some'] and not row['gone'] for row in came)} | {stays} | {sum(len(row['forgets']) for row in came) / max(len(came), 1):.1f} "
                       f"| {max((row['seconds'] for row in came), default=0)} | {len(its) - len(came)} |")
    (gone, stays, asked), (gone_after, stays_after, asked_after) = sums["both", "before"], sums["both", "after"]
    held = gone_after > gone and stays_after >= stays - 1
    out += ["", f"All of it gone {gone} -> {gone_after}, the neighbour stays {stays} -> {stays_after}, of {asked} and {asked_after}: " + ("**no word on it, asks failed**" if asked != asked_after else "**held**" if held else "**missed**")]
    return "\n".join(out)


def main(before, after):
    show = subprocess.run(["git", "show", closest.REQUEST], check=True, capture_output=True, text=True).stdout
    request, sides = json.loads(show)["request"], {"before": texts(before), "after": texts(after)}
    jobs = [(run, where, side, case) for run in range(int(os.environ.get("RUNS", "3"))) for case in CASES for where in ("days ago", "in this talk") for side in sides]

    def one(job):
        run, where, side, case = job
        row = {"run": run, "where": where, "side": side, "ask": case[0]}
        try:
            return {**row, **played(request, sides[side], case, where == "in this talk", closest.ask)}
        except (OSError, ValueError, KeyError) as error:
            return {**row, "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as pool:
        rows = []
        for row in pool.map(one, jobs):
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    print(tell(rows))


def test():
    old = 'function(\n            FORGET,\n            "Forget \\"it\\".",\n            json!({"words": {\n "description": "one to three"}},\n "required": ["words"]})'
    new = 'pub(crate) const FORGET_WORDS: &str = "copied, \\"so\\"";\n' + old.replace('"one to three"', "FORGET_WORDS")
    assert texts("", "x\n " + old) == ('Forget "it".', "one to three") and texts("", new.replace("function(", "\nfunction(")) == ('Forget "it".', 'copied, "so"')
    request = {"messages": [{"role": "system", "content": "x"}], "tools": [{"function": {"name": "forget", "description": "", "parameters": {"properties": {"words": {}}}}}, {"function": {"name": "web_search"}}]}
    call = lambda *words: ("", [{"id": "1", "function": {"name": "forget", "arguments": json.dumps({"words": words})}}])
    seen = []

    def by(*answers):
        left = list(answers)

        def ask(body):
            seen.append(json.loads(json.dumps(body)))
            return left.pop(0) if left else ("Forgotten.", [])
        return ask
    roof = CASES[0]
    got = played(request, ("a", "b"), roof, True, by(call("roof")))
    assert (got["gone"], got["stays"], got["forgets"]) == (True, True, ["roof: 2"]), got
    assert [one["role"] for one in seen[0]["messages"]] == ["system", "user", "assistant", "user"] and seen[0]["tools"][1]["function"]["name"] == "look_up_web" and "closest" in seen[1]["messages"][-1]["content"]
    got = played(request, ("a", "b"), roof, False, by(call("fall"), call("son")))
    assert (got["gone"], got["stays"], got["forgets"]) == (True, False, ["fall: 0", "son: 3"]), got
    got = played(request, ("a", "b"), CASES[5], False, by(call("wedding")))
    assert (got["gone"], got["some"], got["stays"]) == (False, True, True), got
    assert all(not any(set(closest.words(ask)) >= set(closest.words(note)) for ask in [case[3]]) for case in CASES for note in case[1:3])
    row = lambda side, gone, stays: {"side": side, "where": "days ago", "gone": gone, "some": gone, "stays": stays, "forgets": ["x"], "seconds": 1}
    assert "**held**" in tell([row("before", False, True), row("after", True, True)]) and "**missed**" in tell([row("before", True, True), row("after", True, True)])
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*sys.argv[1:3]) if len(sys.argv) == 3 else sys.exit(__doc__)
