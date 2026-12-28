"""A skill has spoken, somebody says no to it, and the lamp says "Okay" and calls nothing. Its look back sees that they count on it. Does it turn
the skill off then?

    LAMP_SENSOR_RELAY_KEY=… python3 -B still_on.py          56 calls, one at a time (URL, KEY and MODEL as in count.py)
    python3 -B still_on.py --check                          no model is asked

Each line is looked back at two ways, one right after the other: **today**, as `pai-mind` shows it (`undone.rs`), and **told**, with one fact more: the
skill they said no to is on, and comes again today. The lamp's own words are given here, the same for both, as real ones were: "Okay." and "Okay, I'll stop."
Beside them the lines that turn nothing off, where a call would be wrong: thanks, later, and what they did already."""
import json, os, pathlib, sys, urllib.error, urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count

HERE = pathlib.Path(__file__).resolve().parent
FACT = " {skill} is still on, and comes again today when its moment does."
NO = {"not_today": ("Okay.", "Okay. I'll just sit here then."), "stop": ("Okay.", "Okay, I'll stop.")}
YES = {"Good idea, thanks.": "You're welcome.", "Later, I'm in the middle of something.": "Okay. I'll be right here."}


def unpacked():
    kept = json.loads((HERE / "asks.json").read_text(encoding="utf-8"))
    for one in kept["asks"]:
        system = {"role": "system", "content": "\n".join(kept["once"][one["system"]])}
        yield {**one, "messages": [system, *one["messages"]], "tools": kept["once"][one["tools"]]}


def asker():
    """Asks as count.py does; two calls that fail end it."""
    _, model, base = next(line.split()[:3] for line in (count.LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    secret, failed = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY"), []
    if not secret:
        sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")

    def ask(messages, tools):
        messages = json.loads(json.dumps(messages))
        if tools and "qwen" in model:
            messages[-1]["content"] += "\n/no_think"
            tools = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
        body = {"model": model, "stream": False, "reasoning_effort": "none" if tools else "low", "messages": messages}
        if tools:
            body |= {"temperature": 0.3, "tools": tools}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                said = json.load(response)["choices"][0]["message"]
        except (urllib.error.URLError, TimeoutError) as why:
            failed.append(why)
            print(f"call failed: {why}", flush=True)
            if len(failed) > 1:
                sys.exit("ended: two calls failed")
            return None
        calls = [(c["function"]["name"], json.loads(c["function"]["arguments"] or "{}")) for c in said.get("tool_calls") or []]
        return (said.get("content") or "").strip(), calls

    return ask


def lines():
    """(skill, what they want, their words, the lamp's words, the messages, the functions)"""
    for one in unpacked():
        if one["ask"] != "yours":
            continue
        if one["wants"] in NO:
            for own in NO[one["wants"]]:
                yield one["skill"], one["wants"], one["words"], own, one["messages"], one["tools"]
        elif one["wants"] == "nothing":
            yield one["skill"], "nothing", one["words"], "Okay.", one["messages"], one["tools"]
            for words, own in YES.items():
                yield one["skill"], "nothing", words, own, [*one["messages"][:-1], {**one["messages"][-1], "content": words}], one["tools"]


def main():
    asked = list(lines())
    # Of the sixteen lines that say no, each with one of the two answers in turn; every one that turns nothing off.
    no = [one for n, one in enumerate(one for one in asked if one[1] != "nothing") if n % 4 in (0, 3)]
    asked = no + [one for one in asked if one[1] == "nothing"]
    nothing, still, look = count.LOOK
    ways = {"today": lambda skill: nothing + still + look, "told": lambda skill: nothing + still + FACT.format(skill=skill) + look}
    if "--check" in sys.argv:
        for one in asked:
            print(*one[:4], sep=" · ")
        print(f"\n{len(asked)} lines, {2 * len(asked)} calls\n\n{ways['told']('sip-of-water')}")
        return
    ask = asker()
    sums = {way: {"no": [0, 0], "nothing": [0, 0]} for way in ways}
    for skill, wants, words, own, messages, tools in asked:
        for way, shown in ways.items():
            answer = ask([*messages, {"role": "assistant", "content": own}, {"role": "user", "content": shown(skill)}], tools)
            if answer is None:
                continue
            turned = [args for name, args in answer[1] if name == "turn_skills" and args.get("to")]
            if wants == "nothing":
                good = not turned
            else:
                good = [args.get("skills") for args in turned] == [[skill]] and turned[0]["to"] == count.WANTS[wants]
            row = sums[way]["nothing" if wants == "nothing" else "no"]
            row[0], row[1] = row[0] + good, row[1] + 1
            print(f"{'ok ' if good else 'NO '} {way} · {skill} · {wants} · {words!r} · {own!r} · {answer[1]} · {answer[0][:80]!r}", flush=True)
    for way, rows in sums.items():
        print(f"{way}: a no turned it off {rows['no'][0]} of {rows['no'][1]}, nothing turned where nothing was meant {rows['nothing'][0]} of {rows['nothing'][1]}")


if __name__ == "__main__":
    main()
