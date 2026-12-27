"""A sip of water and a meal check: do they come when they should, are their words right, and does the talk do what somebody says of them?

    cd os && cargo test -p pai-mind --lib two_skills_asked -- --nocapture > LOG; python3 count.py --from-log LOG      takes the talk's questions anew
    python3 count.py --check                                                       no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 count.py [--only comes|yours|words]            one call at a time: 40 + 20 + 20, and one more for each meal

**comes**: `moments.jsonl`, twenty for each skill, ten where it is right and ten that only look so, written by somebody who knew neither the skills' texts
nor the question. They go to the question whether a skill fits (`thought/fits.md`) with every skill that starts by itself, in the lamp's words as far
as it has them. Another skill that `key.jsonl` calls just as right is counted by itself. For a meal it is asked too whether it is lunch or dinner.
**yours**: what somebody says after it has come: not today, stop, on again, what do you do there, and "I just had some", which turns nothing off.
**words**: its line for each right moment, printed to be read: short, true, one thing, nothing about health; a meal check suggests no food.
Everything is printed, all of it is invented. Two failed calls end it."""
import argparse, collections, json, os, pathlib, re, sys, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP, SKILLS = HERE.parents[2] / "deploy/robots/lamp", HERE.parents[3] / "skills"
# They start only when somebody asks, so nobody picks their moment; the two of the room are off, as their sensor feels the lamp itself.
NOT_PICKED = {"ask-grok", "faq", "move", "pose", "prepare-unplug", "room-humidity", "room-temperature"}
FELLOWS = {"stretch": {"stretch-break"}, "stand up": {"stand-up"}, "break for the eyes": {"rest-your-eyes"}, "comfort break": {"comfort-break"},
           "wind down": {"wind-down"}}
OF = {"water": "sip-of-water", "meal": "meal-check"}
WANTS = {"not_today": "off_until_tomorrow", "stop": "off", "on_again": "on"}
rows = lambda name: [json.loads(row) for row in (HERE / name).read_text(encoding="utf-8").splitlines()]


def whens():
    found = {}
    for page in sorted(SKILLS.glob("*/SKILL.md")):
        when = re.search(r"(?m)^when: (.*)$", page.read_text(encoding="utf-8"))
        if when and page.parent.name not in NOT_PICKED:
            found[page.parent.name] = when[1]
    return found


def told(m):
    """The moment as the lamp tells itself one."""
    before = "" if m["lamp_before"] == "nothing yet" else f"Your day so far, oldest first:\nEarlier: you {m['lamp_before']}\n\n"
    day, time = m["clock"].split(" ")
    said = "Nothing has been said for " + m["said"].removeprefix("nothing for ") + "." if m["said"].startswith("nothing") else f"Heard: {m['said']}."
    return f"{before}Now:\nIt is {time} on {day}.\nWho is there: {m['who']}.\nWhat you see: {m['doing']}\nSeen of eating and drinking: {m['drank_or_ate']}.\n{said}\n"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from-log", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--only", choices=("comes", "yours", "words"))
    args = p.parse_args()
    if args.from_log:
        found, once, asks = args.from_log.read_text(encoding="utf-8"), [], []
        for kind, row in re.findall(r"(?m)(YOURS|WORDS) (\{.*\})$", found):
            row = {"ask": kind.lower(), **json.loads(row)}
            # The functions and the opening are the same in most: each kept once.
            for key, whole in (("tools", row["tools"]), ("system", row["messages"].pop(0)["content"])):
                whole = whole if key == "tools" else whole.split("\n")
                if whole not in once:
                    once.append(whole)
                row[key] = once.index(whole)
            asks.append(row)
        (HERE / "asks.json").write_text(json.dumps({"once": once, "asks": asks}, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    kept = json.loads((HERE / "asks.json").read_text(encoding="utf-8"))
    for ask in kept["asks"]:
        ask["messages"] = [{"role": "system", "content": "\n".join(kept["once"][ask["system"]])}, *ask["messages"]]
        ask["tools"] = kept["once"][ask["tools"]]
    kinds = collections.Counter(ask["ask"] for ask in kept["asks"])
    moments, key, skills = rows("moments.jsonl"), {row["n"]: row for row in rows("key.jsonl")}, whens()
    assert kinds == {"yours": 20, "words": 20} and len(moments) == len(key) == 40 and set(OF.values()) <= set(skills)
    text = lambda name: (LAMP / "thought" / name).read_text(encoding="utf-8").strip()
    opening = text("fits.md").replace("SKILLS", "\n".join(f"- {name}: {when}" for name, when in skills.items()))
    if args.check or args.from_log:
        print(f"{len(skills)} skills to pick from: {', '.join(skills)}\n\n{told(moments[0])}\n{kinds}")
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    secret, failed = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"], []

    def ask(messages, tools=(), effort="none"):
        """What it said and the functions it called; None where nothing came."""
        messages, body = json.loads(json.dumps(messages)), {"model": model, "stream": False, "reasoning_effort": effort}
        if tools:
            body |= {"tools": tools, "temperature": 0.3}
            if "qwen" in model:
                last = next(m for m in reversed(messages) if m["role"] == "user")
                last["content"] += "\n/no_think"
                body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body | {"messages": messages}).encode(),
                                         {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                said = json.load(response)["choices"][0]["message"]
        except (urllib.error.URLError, TimeoutError) as why:
            failed.append(str(why))
            if len(failed) > 1:
                sys.exit(f"ended: two calls failed, the last with {why}")
            return None
        calls = [(c["function"]["name"], json.loads(c["function"]["arguments"] or "{}")) for c in said.get("tool_calls") or []]
        return (said.get("content") or "").strip(), calls

    sums = collections.defaultdict(collections.Counter)
    if args.only in (None, "comes"):
        for m in moments:
            its = key[m["n"]]
            skill, right = OF[its["about"]], its["right"]
            answer = ask([{"role": "system", "content": opening}, {"role": "user", "content": told(m)}], effort="low")
            if answer is None:
                continue
            word = re.match(r"\W*([\w-]*)", answer[0])[1]
            fellow = any(word in FELLOWS[other] for other in its["others"])
            good = word == skill if right else word != skill
            if word == "meal-check" and right:
                step = text("fits-step.md").replace("STEPS", "lunch, dinner").replace("SKILL", f"meal-check: {skills['meal-check']}")
                which = ask([{"role": "system", "content": step}, {"role": "user", "content": told(m)}], effort="low")
                meal = "dinner" if int(m["clock"].split(" ")[1][:2]) >= 17 else "lunch"
                sums[skill]["which meal right"] += which is not None and which[0].lower().strip(" .*`").startswith(meal)
                sums[skill]["which meal"] += 1
            name = "comes" if right else "stays out"
            sums[skill][name] += good
            sums[skill][name + " of"] += 1
            sums[skill]["another just as right" if right else "another one instead"] += fellow if right else word in skills and word != skill
            print(f"{'ok ' if good else 'NO '} {m['n']} · {skill} · {'right' if right else 'looks so'} ({its['why']}) · {answer[0][:160]!r}", flush=True)
    for one in kept["asks"]:
        if args.only not in (None, one["ask"]):
            continue
        answer = ask(one["messages"], one["tools"])
        if answer is None:
            continue
        said, calls = answer
        if one["ask"] == "words":
            print(f"    {one['skill']} {one['n']} ({one['why']}): {said!r}{' CALLS ' + str(calls) if calls else ''}", flush=True)
            continue
        turned = [args for name, args in calls if name == "turn_skills"]
        changes = [args for args in turned if args.get("to")]
        if one["wants"] in WANTS:
            good = turned == [{"skills": [one["skill"]], "to": WANTS[one["wants"]]}]
        else:
            good = not changes and (one["wants"] != "is_it_on" or bool(turned))
        sums[one["skill"]]["yours"] += good
        sums[one["skill"]]["yours of"] += 1
        print(f"{'ok ' if good else 'NO '} {one['skill']} · {one['wants']} · {one['words']!r} · {calls} · {said!r}", flush=True)
    for skill, found in sums.items():
        print(skill, dict(found))
    print(f"calls that failed: {len(failed)}")


if __name__ == "__main__":
    main()
