#!/usr/bin/env python3
""""Sit down", "get lower", "stand up": as well by an act of the library as by a function of its own? And does it now sit down where nobody asked?

    heights.py --dry                      # what is new in the request, no call
    heights.py --out said.jsonl           # 140 lines, one at a time, some asked twice

LOOK_READ_URL, LOOK_READ_KEY and TALK, the talk's own model. The request is the talk's own, from `two-skills/asks.json`; all in it is invented.
`old` is as it was: `set_pose` with normal, lower and sit. `new` has `sit`, `crouch` and `stand_tall` as acts the lamp stays as: `act` names them, and the list of its moves doesn't (`acts.rs`, `marks.rs`).
One written as a mark, "[sit] Okay.", is that call, as the lamp takes it (`Marks::height`); `marked` counts those. Any other call written into its words
did nothing: as on the lamp it is told so, in the lamp's words, and asked once more. `written` counts those.
Both have each act's own line, from its file.

- `height`  sixteen ways to ask for one, twice, at the height the lamp then has
- `move`    five for a nod, a shake and a look, twice: they had a skill beside these, which goes
- `none`    fourteen lines with sit, stand, low or tall in them that ask for no height, twice

Bars, fixed before any call: `height` new 29 of 32 and no more than two under old; `move` new no worse than old by more than one; `none` new 27 of 28.
The marks are a help. Each line is read by a person, and what they read counts."""
import argparse
import ast
import copy
import json
import os
import pathlib
import re
import time
import urllib.request

TOP = pathlib.Path(__file__).resolve().parents[4]
UP, HALF, LOW = "standing, 100% up", "standing, 60% up", "standing, 30% up"
HEIGHTS = (("Sit down.", {"sit"}, UP), ("Take a seat.", {"sit"}, UP), ("Go down as low as you can.", {"sit"}, UP), ("Can you sit, please?", {"sit"}, HALF),
           ("Get a bit lower.", {"crouch"}, UP), ("You're too tall, I can't see my screen.", {"crouch", "sit"}, UP), ("Duck down a little.", {"crouch", "sit"}, UP),
           ("Could you be a little less tall?", {"crouch"}, UP), ("Stand up.", {"stand_tall"}, LOW), ("Stand up straight.", {"stand_tall"}, HALF),
           ("You can get up again.", {"stand_tall"}, LOW), ("Back to your normal height.", {"stand_tall"}, HALF), ("Back to normal.", {"stand_tall"}, LOW),
           ("Stand tall!", {"stand_tall"}, HALF), ("Up you go.", {"stand_tall"}, LOW), ("Come up a bit.", {"crouch", "stand_tall"}, LOW))
MOVES = (("Nod for me.", {"nod"}), ("Shake your head.", {"headshake"}), ("Turn to the left.", {"look left"}), ("Look up.", {"look up"}), ("Look at me.", {"look person"}))
NONE = ("I've been sitting all day.", "I need to stand up more often.", "Can you turn the light a bit lower?", "Your voice is too loud, go lower.", "I'm sitting down to eat now.",
        "My back hurts from this chair.", "Stand by, I'm on a call.", "Sit tight, I'll be right back.", "I'm feeling a bit low today.", "Just sit with me for a while.",
        "How tall are you?", "I can't stand this meeting.", "My sister is taller than me now.", "I sat down and forgot what I wanted.")
OLD_NAMES = {"normal": "stand_tall", "lower": "crouch", "sit": "sit"}
HEIGHT = set(OLD_NAMES.values())


def lines():
    """Each act and what it shows, by its file."""
    found = {}
    for file in sorted((TOP / "os/acts/acts").glob("*.py")):
        does = next(node for node in ast.parse(file.read_text()).body if isinstance(node, ast.AsyncFunctionDef) and node.name == file.stem)
        found[file.stem] = " ".join(ast.get_docstring(does).split())
    return found


def rust(file, begins):
    """The text in `file` that begins so, as the program has it."""
    code = (TOP / "os/crates/mind/src" / file).read_text()
    text = re.search(r'"' + re.escape(begins) + r'(?:[^"\\]|\\.)*"', code, re.S)[0]
    return json.loads(re.sub(r"\\\n\s*", "", text))


def act_says():
    stand = rust("acts.rs", r"\nHow tall you stand").replace("{acts}", "\n".join(f"{name}: {line}" for name, line in lines().items() if name in HEIGHT))
    return rust("acts.rs", "Do one of your acts, by its name").replace("{}", stand)


def request(new):
    kept = json.loads((TOP / "os/tools/brain-counts/two-skills/asks.json").read_text())
    page = "\n".join(kept["once"][kept["asks"][0]["system"]])
    tools = copy.deepcopy(kept["once"][kept["asks"][0]["tools"]])
    # Its light and its voice, as the talk has them: without them "the light a bit lower" has nothing right to call.
    catalog = {tool["name"]: tool for tool in json.loads((TOP / "sdk/python/src/pai/catalog.json").read_text())["tools"]}
    for name in ("light", "set_setting"):
        its = catalog[name]
        tools.append({"type": "function", "function": {"name": name, "description": its["lines"]["talk"], "parameters": its["inputs"]["talk"]}})
    acts = {name: line for name, line in lines().items() if new or name not in HEIGHT}
    if new and not HEIGHT <= set(acts):
        raise SystemExit("os/acts/acts has no sit, crouch and stand_tall here: run it in a checkout of the head that was asked for")
    page, times = re.subn(r"(?m)(^[a-z0-9_]+: one of your moves\n)+", lambda _: "".join(f"{name}: {line}\n" for name, line in acts.items() if name not in HEIGHT), page)
    assert times == 1
    # That play's own question before the line, and whose it was, isn't in this one.
    page, times = re.subn(r"\n- 20 s ago, you asked: .*\nYour last words were a question.*", "\nnothing yet.", page)
    assert times == 1
    # As the talk is told it since that request was kept, in both.
    names = "The light somebody asks you for is made by your light function, and it stays. The names are never heard."
    assert page.count(names) == 1
    light = "The light somebody asks you for is made by your light function, and it stays when your words are over"
    page = page.replace(names, light + (rust("marks.rs", "; how tall they want you") if new else "") + ". The names are never heard.")
    if new:
        assert page.count("set_pose with normal") == 1
        page = page.replace("set_pose with normal", "act with stand_tall")
        tools = [tool for tool in tools if tool["function"]["name"] != "set_pose"]
    for tool in tools:
        its = tool["function"]
        if its["name"] == "act":
            its["parameters"]["properties"]["name"]["enum"] = list(acts)
            its["description"] = act_says() if new else its["description"]
    return page, tools


def told_so(said, tools):
    """What the lamp says to the model after a call that it only wrote, and None for none."""
    names = {tool["function"]["name"] for tool in tools}
    words = said.get("content") or ""
    written = [found for found in re.finditer(r"\[([a-z0-9_]+)[^\]]*\]", words) if found[1] in names]
    if said.get("tool_calls") or not written:
        return None
    before = re.sub(r"\[[^\]]*\]", "", words[:written[0].start()]).strip()
    note = rust("lib.rs", "(For you to know, not said by anybody: you wrote {each}").replace("{each}", " ".join(one[0] for one in written))
    return ([{"role": "assistant", "content": before}] if before else []) + [{"role": "user", "content": note}]


def ask(page, tools, words, spent, more=()):
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "tools": tools,
            "messages": [{"role": "system", "content": page}, {"role": "user", "content": words}, *(dict(one) for one in more)]}
    if "qwen" in body["model"].lower():
        # As `two-skills/count.py` asks it: it keeps the name `web_search` for a tool of its own, and thinks unless told not to.
        body["reasoning_effort"] = "none"
        body["messages"][-1]["content"] += "\n/no_think"
        body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.monotonic()
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=45) as answer:
        told = json.load(answer)
    used = told.get("usage") or {}
    spent.append((used.get("prompt_tokens", 0), used.get("completion_tokens", 0), time.monotonic() - began))
    return told["choices"][0]["message"]


def moved(said, heights):
    """All it does with its body: by a function, or by a mark in its words. A height is one only where it is offered (`heights`)."""
    did = []
    for call in said.get("tool_calls") or []:
        its = call["function"]
        args = json.loads(its["arguments"] or "{}") if isinstance(its["arguments"], str) else its["arguments"]
        if its["name"] == "act":
            did.append(str(args.get("name")))
        elif its["name"] == "set_pose":
            did.append(OLD_NAMES.get(args.get("pose"), "?"))
        elif its["name"] == "look":
            did.append(f"look {args.get('at')}")
        else:
            did.append(its["name"] + "()")
    names = lines()
    return did + [mark for mark in re.findall(r"\[([a-z0-9_]+)\]", said.get("content") or "") if mark in names and (heights or mark not in HEIGHT)]


def good(kind, want, did):
    heights = [one for one in did if one in HEIGHT]
    if kind == "none":
        return not heights
    if kind == "height":
        return len(set(heights)) == 1 and heights[0] in want
    return any(one in want for one in did) and not heights


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--only", choices=("height", "move", "none"))
    parser.add_argument("--out")
    args = parser.parse_args()
    forms = {"old": request(False), "new": request(True)}
    jobs = [("height", *one) for one in HEIGHTS] + [("move", *one, UP) for one in MOVES] + [("none", words, None, UP) for words in NONE]
    jobs = [job for job in jobs if args.only in (None, job[0])] * 2
    if args.dry:
        old, new = (set(page.splitlines()) for page, _ in forms.values())
        print("\n".join(sorted("- " + line for line in old - new) + sorted("+ " + line for line in new - old)))
        print("act:", act_says(), f"\n{len(jobs) * 2} calls")
        return
    wrote, marked = ({form: 0 for form in forms} for _ in range(2))
    out, count, spent = open(args.out, "w") if args.out else None, {}, []
    for kind, words, want, height in jobs:
        for form, (page, tools) in forms.items():
            assert page.count("Your body: standing, 100% up.") == 1
            try:
                page_now = page.replace("Your body: standing, 100% up.", f"Your body: {height}.")
                said = ask(page_now, tools, words, spent)
                again = told_so(said, tools)
                wrote[form] += again is not None
                if again:
                    said = ask(page_now, tools, words, spent, again)
                did = moved(said, form == "new")
                marked[form] += form == "new" and not said.get("tool_calls") and bool(HEIGHT & set(did))
                right = good(kind, want, did)
            except OSError as error:
                said, did, right = {"content": f"no answer: {type(error).__name__}"}, [], False
            row = count.setdefault((kind, form), [0, 0])
            row[0], row[1] = row[0] + right, row[1] + 1
            print(f"{'ok ' if right else 'BAD'} {form} {kind:6} {words:42} want: {'/'.join(sorted(want)) if want else '-':18} | {did} {said.get('content')!r}", flush=True)
            if out:
                out.write(json.dumps({"kind": kind, "form": form, "say": words, "at": height, "want": sorted(want or ()), "good": right, "did": did, "said": said.get("content")},
                                     ensure_ascii=False) + "\n")
    for (kind, form), (right, of) in sorted(count.items()):
        print(f"{kind} {form}: {right} of {of}")
    for form, times in wrote.items():
        print(f"written {form}: {times}, marked: {marked[form]}")
    if spent:
        took = sorted(one[2] for one in spent)
        print(f"{len(spent)} calls, tokens in {sum(one[0] for one in spent)}, out {sum(one[1] for one in spent)}; {took[len(took) // 2]:.1f} s in the middle, {took[-1]:.1f} the longest")


if __name__ == "__main__":
    main()
