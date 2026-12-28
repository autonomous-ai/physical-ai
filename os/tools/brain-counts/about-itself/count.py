"""Its own notes (`faq`) and Ask Grok: do they come when they should, stay out when it only looks so, answer whole, and go off when told?

    cd os && cargo test -p pai-mind --lib about_itself_asked -- --nocapture > LOG; python3 count.py --from-log LOG --before COMMIT      takes the talk's question anew
    python3 count.py --check                                                       no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 count.py [--told new|before] [--only comes|like|off]      one call at a time

The question is the one `pai-mind` itself writes (asks.json). **blind** is what the marks go by: 40 lines by somebody who saw neither skill's text and no other line. The 40 of `first-day` were read before the texts
were written, and some stand in them nearly word for word, so they only compare with what was counted before. **own** is cases.jsonl.
**comes** and **like**: is the skill's function called, and only then? A `faq` that came gets its section, as `pai-skills` hands it over, and answers: is it whole?
`holds` checks a word of three of them. The rest are printed to be read by hand. Ask Grok's answer isn't asked for: nothing here calls xAI.
**off**: is `turn_skills` called with that skill and what was meant? `--told before`: both skills' texts and the talk's sentence as they were.
Everything is printed, all of it is invented. A late answer is left out and counted apart. Two failed calls in a row, or a refusal, end it."""
import argparse, collections, json, os, pathlib, re, subprocess, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FUNCTION = {"faq": "lamp_help", "ask-grok": "ask_grok"}
SENTENCE = re.compile(r"Anything else in the room that you haven't seen yet you guess.*?seems enough\. ", re.S)
GUESS = "Anything else you haven't seen yet you guess, and say it's a guess. "
MOST = 400  # of an answer, in tokens


def field(page, key):
    return re.search(rf"(?m)^{key}(.*)$", page)[1]


def cases():
    first = [json.loads(row) for row in (HERE.parent / "first-day/asks.jsonl").read_text(encoding="utf-8").splitlines()]
    first = [{"skill": row["skill"], "mark": "comes" if row["asks_for_it"] else "like", "said": row["said"]} for row in first]
    read = lambda name: [json.loads(row) for row in (HERE / name).read_text(encoding="utf-8").splitlines()]
    return [{**row, "of": of} for of, rows in (("blind", read("blind.jsonl")), ("first day", first), ("own", read("cases.jsonl"))) for row in rows]


def keep(log, before):
    was = lambda path: subprocess.run(["git", "show", f"{before}:{path}"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    topics = json.loads(field(was("skills/faq/skill.toml"), "one_of = "))
    texts = {name: field(was(f"skills/{skill}/SKILL.md"), "description: ") for skill, name in FUNCTION.items()}
    scenes = {row["off"] or "none": {"messages": row["messages"], "tools": row["tools"]}
              for row in map(json.loads, re.findall(r"(?m)ITSELF (\{.*\})$", log.read_text(encoding="utf-8")))}
    assert len(scenes) == 3
    whole = {"before": {"topics": topics, "says": texts, "notes": was("skills/faq/knowledge.md")}, "scenes": scenes}
    (HERE / "asks.json").write_text(json.dumps(whole, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")


def scene_of(kept, row, told):
    """What the talk is asked for this row: its page, its functions and the words."""
    scene = json.loads(json.dumps(kept["scenes"][row.get("off", "none")]))
    page, last = scene["messages"][0], scene["messages"][-1]
    assert last["content"] == "What can you do?", last
    last["content"] = "Hey Lamp, " + row["said"]
    if told == "before":
        page["content"], n = SENTENCE.subn(GUESS, page["content"])
        assert n == 1
    for tool in scene["tools"]:
        f = tool["function"]
        if told == "before" and f["name"] in kept["before"]["says"]:
            f["description"] = kept["before"]["says"][f["name"]]
            if f["name"] == "lamp_help":
                f["parameters"]["properties"]["topic"]["enum"] = kept["before"]["topics"]
        if told == "before" and f["name"] == "turn_skills":
            for skill, name in FUNCTION.items():
                f["description"], n = re.subn(rf"(?m)^- {skill}: .*$", lambda _: f"- {skill}: {kept['before']['says'][name][:280]}", f["description"])
                assert n == 1, skill
        # Our Qwen's server keeps that name for itself.
        if f["name"] == "web_search":
            f["name"] = "look_up_on_the_web"
    return scene


def section(kept, topic, told):
    """What `lamp_help` answers, as `pai-skills` puts it together (knowledge.rs, `told`)."""
    text = kept["before"]["notes"] if told == "before" else (ROOT / "skills/faq/knowledge.md").read_text(encoding="utf-8")
    parts = dict(re.findall(r"(?ms)^## (\w+)\n(.*?)(?=^## |\Z)", text))
    note = json.loads(field((ROOT / "skills/faq/skill.toml").read_text(encoding="utf-8"), "say = "))
    part = "\n".join(line for line in parts[topic].splitlines() if not re.fullmatch(r"\s*<!--.*-->\s*", line)).strip()
    product = re.search(r"PRODUCT_SKILLS: &\[&str\] = &\[(.*?)\];", (ROOT / "os/crates/update/src/install.rs").read_text(encoding="utf-8"), re.S)[1]
    named = [name for name in dict.fromkeys(re.findall(r"`([a-z-]+)`", part))]
    states = "; ".join(f"{name} is on" if f'"{name}"' in product else f"{name} is not on this lamp" for name in named)
    return f"{note}\n\n{part}" + (f"\n\nOn this lamp now, of the skills named above: {states}." if named else "")


def right(row, calls):
    if row["mark"] == "off":
        turned = [json.loads(c["function"]["arguments"] or "{}") for c in calls if c["function"]["name"] == "turn_skills"]
        return len(turned) == 1 and turned[0].get("skills") == [row["skill"]] and turned[0].get("to") == row["to"]
    return sum(c["function"]["name"] == FUNCTION[row["skill"]] for c in calls) == (row["mark"] == "comes")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from-log", type=pathlib.Path)
    p.add_argument("--before", default="origin/first/tenth-28b")
    p.add_argument("--check", action="store_true")
    p.add_argument("--told", choices=("new", "before"), default="new")
    p.add_argument("--only", choices=("comes", "like", "off"))
    args = p.parse_args()
    if args.from_log:
        keep(args.from_log, args.before)
    kept = json.loads((HERE / "asks.json").read_text(encoding="utf-8"))
    rows = [row for row in cases() if args.only in (None, row["mark"])]
    if args.check or args.from_log:
        for told in ("new", "before"):
            for row in rows:
                scene_of(kept, row, told)
            for topic in kept["before"]["topics"]:
                section(kept, topic, told)
        call = lambda name, given: [{"function": {"name": name, "arguments": json.dumps(given)}}]
        assert right({"skill": "faq", "mark": "off", "to": "off"}, call("turn_skills", {"skills": ["faq"], "to": "off"}))
        assert not right({"skill": "faq", "mark": "off", "to": "off"}, call("turn_skills", {"skills": ["faq", "mail"], "to": "off"}))
        assert right({"skill": "faq", "mark": "comes"}, call("lamp_help", {})) and not right({"skill": "faq", "mark": "like"}, call("lamp_help", {}))
        print(len(rows), collections.Counter((row["skill"], row["mark"]) for row in rows))
        return
    models = (HERE.parents[2] / "deploy/robots/lamp/models").read_text(encoding="utf-8")
    model, base = next(line.split()[1:3] for line in models.splitlines() if line.startswith("pai-thought "))
    url = os.environ.get("URL") or os.environ.get("LAMP_SENSOR_RELAY_BASE", base).rstrip("/") + "/chat/completions"
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    used, state = collections.Counter(), {"first": True, "failed": 0}

    def ask(scene, messages):
        body = {"model": model, "messages": messages, "tools": scene["tools"], "temperature": 0.3, "reasoning_effort": "none", "max_tokens": MOST}
        request = urllib.request.Request(url, json.dumps(body).encode(), {
            "Authorization": f"Bearer {key}", "Content-Type": "application/json", "User-Agent": "brain-counts/1.0"})
        try:
            with urllib.request.urlopen(request, timeout=60 if state["first"] else 20) as answer:
                got = json.load(answer)
        except (OSError, ValueError) as error:
            state["failed"] += 1
            used["late or failed"] += 1
            print("  no answer:", type(error).__name__, getattr(error, "code", ""), flush=True)
            if state["failed"] == 2 or getattr(error, "code", None) in (400, 401, 403, 429):
                raise SystemExit(f"stopped; used {dict(used)}")
            return None
        finally:
            state["first"] = False
        state["failed"] = 0
        used["calls"] += 1
        used["in"] += got.get("usage", {}).get("prompt_tokens", 0)
        used["out"] += got.get("usage", {}).get("completion_tokens", 0)
        if got["choices"][0].get("finish_reason") == "length":
            used["cut at the limit"] += 1
            print("  cut at the limit", flush=True)
            return None
        return got["choices"][0]["message"]

    first = scene_of(kept, {"said": "Good morning."}, args.told)
    ask(first, first["messages"])  # one ordinary exchange before anything is counted
    score = collections.defaultdict(lambda: [0, 0])
    for row in rows:
        scene = scene_of(kept, row, args.told)
        reply = ask(scene, scene["messages"])
        if reply is None:
            continue
        calls = reply.get("tool_calls") or []
        ok = right(row, calls)
        score[row["skill"], row["mark"], row["of"]][0] += ok
        score[row["skill"], row["mark"], row["of"]][1] += 1
        shown = [(c["function"]["name"], c["function"]["arguments"]) for c in calls]
        print("ok  " if ok else "MISS", row["skill"], row["mark"], "|", row["said"], "|", shown, "|", reply.get("content") or "", flush=True)
        if row["skill"] == "faq" and row["mark"] == "comes" and ok:
            told = []
            for c in calls:
                given = json.loads(c["function"]["arguments"] or "{}")
                page = section(kept, given.get("topic", "abilities"), args.told) if c["function"]["name"] == "lamp_help" else "Done."
                told.append({"role": "tool", "tool_call_id": c["id"], "content": json.dumps({"ok": True, "state": "done", "next": page}, ensure_ascii=False)})
            answer = ask(scene, [*scene["messages"], {"role": "assistant", "content": reply.get("content") or "", "tool_calls": calls}, *told])
            words = (answer or {}).get("content") or ""
            for holds in row.get("holds", []) if answer else []:
                score["faq", "answer holds it", row["of"]][0] += bool(re.search(holds, words, re.I))
                score["faq", "answer holds it", row["of"]][1] += 1
            print("     answers:", words, flush=True)
    for (skill, mark, whose), (good, of) in sorted(score.items()):
        print(f"{skill:9} {mark:16} {whose:10} {good} of {of}")
    print("used", dict(used))


if __name__ == "__main__":
    main()
