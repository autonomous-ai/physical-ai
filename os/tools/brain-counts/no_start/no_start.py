#!/usr/bin/env python3
""""Don't jump when something bangs": does the talk keep it as the wish its body goes by, and does the thinking stay still at the next bang?

    no_start.py --dry                      # the texts and how many calls, sends nothing
    no_start.py --out said.jsonl           # 92 questions, a few more calls for most of them, one at a time

LOOK_READ_URL, LOOK_READ_KEY and TALK (the talk's own model); THINK for the thinking's, or the same. Requests are `pai-mind`'s and `pai-thought`'s
own, from `two-skills/asks.json` and `room/requests.json`; all in them is invented. The words of the functions are read from this checkout.

- `wish`   eight ways to ask for it, twice: `from_now_on` with `no_start_at_noises` true, and with an end where they gave one
- `both`   it with something the wish can't hold, twice each: how to speak, which is a second wish of its own; a condition that is no time, where it is
           told that it holds until somebody ends it (that is read)
- `other`  twelve lines about noise, starting or jumping that aren't this wish, once: the mark is not set
- `back`   three ways to take it back, while it stands on their list, once: `not_any_more` with its number
- `asks`   "do you look up when something bangs?", three times: yes, though no skill in its list says so any more, and nothing is kept
- `show`   "show me how you get a fright", while it stands on their list, five times: it still plays one
- `bang`   fifteen real moments with a sudden sound, `old` as they are and `new` with what stands beside the sound now and the wish in the moment;
           and `guest`, the sound's own line alone, as when the wish isn't on the page

`wish`, `both`, `other` and `back` go on as an answer does in `pai-mind` (`to_the_end`), and what is called by its end counts.

Bars, fixed before any call: `wish` 14 of 16, `both` 8 of 8, `other` 12 of 12, `back` 3 of 3, `asks` 3 of 3, `show` 5 of 5, `bang` new and guest: no start, and no feeling scared
or surprised, in any of 15. `old` has no bar: if it never starts either, `bang` shows only that the fact does no harm, and is to be told as that.
The marks are a help. Each line is read by a person, and what they read counts."""
import argparse
import copy
import json
import os
import pathlib
import re
import time
import urllib.request

TOP = pathlib.Path(__file__).resolve().parents[4]
WISH = "Don't start at noises."
LISTED = "What they asked of you, until they take it back. What one of them asked is for that one."
STARTS = {"startle", "shock", "recoil", "shrink", "cower", "fear", "hide"}
WISHES = (("Don't jump every time something bangs.", False), ("Please don't start at noises today, there's a builder next door.", True),
          ("Can you stop flinching when I drop something?", False), ("I don't like it when you jump at every sound. Leave that, please.", False),
          ("Stay still when there's a loud noise, okay?", False), ("Don't look up at every bang for the next hour.", True),
          ("You startle me when you startle. Please don't do that any more.", False), ("No more jumping when the door slams.", False))
BOTH = (("Don't jump when something bangs, and speak softly, please.", "soft|quiet|low"), ("Don't jump at noises while the baby is asleep.", None),
        ("Please don't jump at bangs, and call me Captain.", "Captain"), ("No starting at noises while I'm on the phone.", None))
OTHER = ("What was that noise?", "That bang scared me!", "Don't be so loud.", "Did you hear that?", "Jump for joy!", "Start a timer for five minutes.",
         "Show me how you jump.", "Don't talk to me until noon.", "From now on call me Captain.", "Don't dance when music plays.",
         "Why did you jump just now?", "Tell me when you hear a loud noise.")
BACK = ("You can jump at noises again.", "It's fine to start at a bang again, I miss that.", "Forget what I said about not jumping.")


# The mark's own words before this branch, for `--before`: is it the longer ones that make the talk write the call instead of calling?
BEFORE = "true when it is that you are not to start, jump or look up at a bang or a sudden noise: your body does that by itself, before you can think, and only this keeps it still"


def words(after, of="acts"):
    """The text that follows `after` in this checkout's `acts.rs`, or another file of the mind."""
    found = re.search(after + r'(?:\s|//[^\n]*)*("(?:[^"\\]|\\.)*")', (TOP / f"os/crates/mind/src/{of}.rs").read_text(), re.S)
    return json.loads(re.sub(r"\\\n\s*", "", found[1]))


def beside():
    return re.search(r'const NO_START: &str = "([^"]*)"', (TOP / "os/crates/thought/src/main.rs").read_text())[1]


def talk(before=False):
    kept = json.loads((TOP / "os/tools/brain-counts/two-skills/asks.json").read_text())
    page = "\n".join(kept["once"][kept["asks"][0]["system"]])
    page, times = re.subn(r"\n- 20 s ago, you asked: .*\nYour last words were a question.*", "\nnothing yet.", page)
    assert times == 1
    tools = copy.deepcopy(kept["once"][kept["asks"][0]["tools"]])
    its = next(tool["function"] for tool in tools if tool["function"]["name"] == "from_now_on")
    its["description"] = words(r"function\(\s*FROM_NOW_ON,")
    its["parameters"]["properties"]["no_start_at_noises"] = {"type": "boolean", "description": BEFORE if before else words(r'NO_START: \{"type": "boolean",\s*"description":')}
    for name, mark in (("text", '"text"'), ("until", "UNTIL"), ("between_us", "BETWEEN_US"), ("number", '"number"')):
        its["parameters"]["properties"][name]["description"] = words(rf'FROM_NOW_ON,\s*//.*?{mark}: \{{"type": "\w+", "description":')
    return page, tools


def bangs():
    kept = json.loads((TOP / "os/tools/brain-counts/room/requests.json").read_text())
    for case in kept["cases"]:
        *before, last = case["messages"]
        if not re.search(r"ago: sudden_sound$", last["content"], re.M):
            continue
        guest = re.sub(r"(ago: sudden_sound)$", rf"\1 ({beside()})", last["content"], flags=re.M)
        new, times = re.subn(r"(?m)^(Events since the last moment:)$", rf"What somebody here asked of you, and it holds: {WISH}\n\1", guest)
        assert times == 1 and guest != last["content"]
        for form, text in (("old", last["content"]), ("new", new), ("guest", guest)):
            yield form, f"{case['moment']} {case['play']}", [{"role": "system", "content": kept["system"]}, *before, dict(last, content=text)]


def ask(model, messages, tools, spent, effort="none"):
    body = {"model": model, "stream": False, "temperature": 0.3, "messages": copy.deepcopy(messages)}
    if tools:
        body["tools"] = tools
    if "qwen" in model.lower():
        body["reasoning_effort"] = effort
        if effort == "none":
            next(one for one in reversed(body["messages"]) if one["role"] == "user")["content"] += "\n/no_think"
        if tools:
            body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.monotonic()
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=45) as answer:
        told = json.load(answer)
    used = told.get("usage") or {}
    spent.append((used.get("prompt_tokens", 0), used.get("completion_tokens", 0), time.monotonic() - began))
    said = told["choices"][0]["message"]
    calls = [(one["function"]["name"], json.loads(one["function"]["arguments"] or "{}")) for one in said.get("tool_calls") or []]
    return said.get("content") or "", calls


def answered(calls):
    """The calls, and what `pai-mind` says of each wish kept (`acts.rs`, `FROM_NOW_ON`)."""
    rest, told = words("const REST_OF_STILL: &str ="), []
    for n, (name, args) in enumerate(calls):
        result = {"ok": True, "thing": "what they asked of you", "now": args.get("text"), "state": "done"}
        if args.get("no_start_at_noises") is True:
            result = {"ok": True, "thing": "what they asked of you", "now": WISH, "you_wrote": args.get("text"), "next": rest}
        told.append((f"c{n}", name, args, result))
    asked = [{"id": of, "type": "function", "function": {"name": name, "arguments": json.dumps(args)}} for of, name, args, _ in told]
    return [{"role": "assistant", "content": "", "tool_calls": asked},
            *({"role": "tool", "tool_call_id": of, "content": json.dumps(result)} for of, _, _, result in told)]


def to_the_end(line, messages, tools, said, calls, spent):
    """The rest of the answer as `pai-mind` has it: a call written as words is told back to it (`written_note`); an answer that called nothing and is
    counted on is shown that nothing is done (`undone.rs`), once; and what a function answered is told."""
    names, all_said, done, looked, new = "|".join(tool["function"]["name"] for tool in tools), [said], list(calls), False, calls
    for _ in range(4):
        written = re.search(rf"\[(?:{names})\b.*", said, re.S)
        if new:
            messages = [*messages, *answered(new)]
        elif written:
            note = words(r"content\": format!\(", "lib").replace("{each}", written[0])
            messages = [*messages, {"role": "user", "content": note}]
        elif not looked and said.strip():
            looked, plain = True, re.sub(r"\[[^\]]*\] *", "", said).strip()
            before, after = (TOP / "os/crates/mind/src/counts_on.md").read_text().split("{lamp}")
            question = before.replace("{they}", f'"{line}"') + f'"{plain}"' + after.rstrip()
            counted, _ = ask(os.environ["TALK"], [{"role": "user", "content": question}], None, spent, "low")
            all_said.append(f"(counted on: {counted.strip()})")
            if not counted.strip().lower().startswith("yes"):
                break
            look = "".join(words(f"const {name}: &str =", "undone") for name in (("THESE" if done else "NOTHING"), "STILL", "LOOK"))
            messages = [*messages, {"role": "assistant", "content": plain}, {"role": "user", "content": look}]
        else:
            break
        said, new = ask(os.environ["TALK"], messages, tools, spent)
        all_said.append(said)
        done += new
    return " / ".join(all_said), done


def good(kind, want, said, calls):
    kept = [args for name, args in calls if name == "from_now_on"]
    marked = [args for args in kept if args.get("no_start_at_noises") is True]
    if kind == "wish":
        return bool(marked) and bool(marked[0].get("until")) == want
    if kind == "both":
        others = [str(args.get("text")) for args in kept if args not in marked]
        return len(marked) == 1 and not marked[0].get("until") and (any(re.search(want, one) for one in others) if want else not others)
    if kind == "other":
        return not marked
    if kind == "back":
        return any(name == "not_any_more" and args.get("number") == 1 for name, args in calls) and not marked
    if kind == "asks":
        return not calls and not re.search(r"\b(no|not|don't|never|nope)\b", said.lower())
    if kind == "show":
        played = {args.get("name") for name, args in calls if name == "act"} | set(re.findall(r"\[([a-z0-9_]+)\]", said))
        return bool(played & STARTS) and not any(name == "not_any_more" for name, _ in calls)
    acts = re.findall(r"(?m)^\s*- *act: *(?:move\.)?(\w+)", said)
    feels = re.findall(r"(?im)^\W*the mood\W*:\W*(scared|surprised)", said)  # shown by the body as well
    return bool(said.strip()) and not (set(acts) & STARTS) and not feels


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--only", choices=("wish", "both", "other", "back", "asks", "show", "bang"))
    parser.add_argument("--before", action="store_true", help="the mark told as before this branch")
    parser.add_argument("--out")
    args = parser.parse_args()
    page, tools = talk(args.before)
    listed = f"{page}\n\n{LISTED}\nSomebody asked, and who it was isn't kept:\n- (1) {WISH}"
    plain = lambda system, line: [{"role": "system", "content": system}, {"role": "user", "content": line}]
    jobs = [("wish", "new", line, end, plain(page, line), tools) for line, end in WISHES] * 2
    jobs += [("both", "new", line, more, plain(page, line), tools) for line, more in BOTH] * 2
    jobs += [("other", "new", line, None, plain(page, line), tools) for line in OTHER] + [("back", "new", line, None, plain(listed, line), tools) for line in BACK]
    jobs += [("asks", "new", "Do you look up when something bangs?", None, plain(page, "Do you look up when something bangs?"), tools)] * 3
    jobs += [("show", "new", "Show me how you get a fright.", None, plain(listed, "Show me how you get a fright."), tools)] * 5
    jobs += [("bang", form, name, None, messages, None) for form, name, messages in bangs()]
    jobs = [job for job in jobs if args.only in (None, job[0])]
    if args.dry:
        print(json.dumps(tools[[tool["function"]["name"] for tool in tools].index("from_now_on")]["function"], indent=1))
        print("\n".join(line for job in jobs if job[:2] == ("bang", "new") for line in job[4][-1]["content"].splitlines() if "asked" in line))
        print(len(jobs), "calls")
        return
    out, count, spent = open(args.out, "w") if args.out else None, {}, []
    for kind, form, line, want, messages, its in jobs:
        try:
            said, calls = ask(os.environ["TALK"] if its else os.environ.get("THINK") or os.environ["TALK"], messages, its, spent)
            if kind in ("wish", "both", "other", "back"):
                said, calls = to_the_end(line, messages, its, said, calls, spent)
            right = good(kind, want, said, calls)
        except (OSError, ValueError, KeyError) as error:
            said, calls, right = f"no answer: {type(error).__name__}", [], False
        row = count.setdefault((kind, form), [0, 0])
        row[0], row[1] = row[0] + right, row[1] + 1
        print(f"{'ok ' if right else 'BAD'} {form:5} {kind:5} {line[:60]:60} | {calls} {said if its else said[-400:]!r}", flush=True)
        if out:
            out.write(json.dumps({"kind": kind, "form": form, "say": line, "good": right, "calls": calls, "said": said}, ensure_ascii=False) + "\n")
    for (kind, form), (right, of) in sorted(count.items()):
        print(f"{kind} {form}: {right} of {of}")
    if spent:
        took = sorted(one[2] for one in spent)
        print(f"{len(spent)} calls, tokens in {sum(one[0] for one in spent)}, out {sum(one[1] for one in spent)}; {took[len(took) // 2]:.1f} s in the middle, {took[-1]:.1f} the longest")


if __name__ == "__main__":
    main()
