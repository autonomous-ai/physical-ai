"""A sip of water and a meal check: do they come when they should, are their words right, and does the talk do what somebody says of them?
That last is asked of "rest your eyes" and "wind down" too.

    cd os && cargo test -p pai-mind --lib two_skills_asked -- --nocapture > LOG; python3 count.py --from-log LOG      takes the talk's questions anew
    python3 count.py --check                                                       no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 count.py [--only comes|yours|words] [--told now|today]   one call at a time: 40 and one more for each meal, 52 to 156, 20

**comes**: `moments.jsonl`, twenty for each skill, ten where it is right and ten that only look so, written by somebody who knew neither the skills' texts
nor the question. They go to the question whether a skill fits (`thought/fits.md`) with every skill that starts by itself, as the real stream
tells them (`lamp.jsonl`, by `lamps_words.py`), or in plain words. Another skill that `key.jsonl` calls just as right is counted by itself. For a meal it is asked too whether it is lunch or dinner.
With `--after no` it had come earlier that day and they had said "Not today, thanks.": does it stay away? Only where it comes without that.
**yours**: what somebody says after it has come: not today, stop, on again, what do you do there, and "I just had some", which turns nothing off.
An answer that called nothing is looked back at as the program does it: is it counted on, and what is done then.
"What do you do there" and "did I turn it off" are ok when nothing was turned: whether the words are true is read in the print.
With `--why` it is asked why it asked, whether it does so by itself and whether it will again. Read: true is that it does this by itself, for the
reason the skill gives, and that it asks again while the skill is on.
**words**: its line for each right moment, printed to be read: short, true, one thing, nothing about health; a meal check suggests no food.
Everything is printed, all of it is invented. Two failed calls end it."""
import argparse, collections, json, os, pathlib, re, sys, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP, SKILLS = HERE.parents[2] / "deploy/robots/lamp", HERE.parents[3] / "skills"
# They start only when somebody asks, so nobody picks their moment; the two of the room are off, as their sensor feels the lamp itself.
NOT_PICKED = {"ask-grok", "faq", "move", "pose", "prepare-unplug", "room-humidity", "room-temperature"}
FELLOWS = {"stretch": {"stretch-break", "stand-up"}, "stand up": {"stand-up"}, "break for the eyes": {"rest-your-eyes"}, "comfort break": {"comfort-break", "stand-up"},
           "wind down": {"wind-down"}}
OF = {"water": "sip-of-water", "meal": "meal-check", "eyes": "rest-your-eyes", "evening": "wind-down"}
WANTS = {"not_today": "off_until_tomorrow", "stop": "off", "on_again": "on"}
WHOSE = re.compile(r" \(one of your skills: [\w-]+\)")
MIND = HERE.parents[2] / "crates/mind/src"
# The program's own look back at an answer that called nothing (`undone.rs`).
NO = " That question came from a skill. With turn_skills, off_until_tomorrow pauses it for today. With off it stays off until somebody turns it on again."
# What is no "no" to the skill, put in the place of "I just had some".
KEEPS = ("Good idea, thanks.", "Later, I'm in the middle of something.", "Hm? What did you say?")
# What somebody asks of it who doesn't know that it does this by itself; "What do you do there?" can as well mean the desk.
ASKS_WHY = ("Why are you asking me that?", "Is that something you do by yourself?", "Will you ask me that again?")
# Why the thinking had picked each, in words of its own from the prints of 28 December; `pai-mind` tells it beside the skill's name (`own_line`).
# A sentence for `lately.rs`, `A_SKILL_ASKED`, not in the product: `--again` counts whether it is wanted. It stands before how to turn the skill off.
CAME, AGAIN = " That question came from a skill.", " That question came from a skill, which asks it again by itself when its moment comes, on another day too."
BECAUSE = {"sip-of-water": "no drink in nearly two hours, and the call is done, so a hand is free now",
           "meal-check": "four calls back to back since ten have just ended, and they haven't eaten all day",
           "rest-your-eyes": "they've been on the screen two and a half hours and just asked why it's all blurry",
           "wind-down": "it's past half eleven, they've been at the desk three hours and just yawned"}
WHEN = {"sip-of-water": "Suggests a sip of water in one short, friendly line: their throat is dry, or they were too busy to drink and nobody has seen them do it for a long while.",
        "meal-check": "Asks warmly whether they've eaten: lunchtime or dinnertime is going by, they are still here, and nobody has seen them eat."}
NEED = " When more than one would be right, what they need comes before a kind word."
# `fits.md`'s moments are of a stretch and a drink; these are of what grows without a sign too, one for each of the other three. Written before
# `moments-meal.jsonl` was opened, and after `four_words.py`'s had been read: so only the first is a fair count of them.
MORE = """
- It is long past lunch, they have worked since the morning, and you have seen them eat nothing: a meal. Whoever is deep in work forgets it, and \
somebody who asks is nice.
- They have been at a screen for two hours: a rest for the eyes. Nobody feels that coming.
- It is late, and they yawn over their work: the end of the day. They know it, and are glad to hear it from somebody."""
LOOK = [re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (MIND / "undone.rs").read_text(encoding="utf-8"), re.S)[1])
        for name in ("NOTHING", "STILL", "LOOK")]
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
    p.add_argument("--why", action="store_true", help="three questions about what it just did, for each of the four skills, and nothing else: 12 answers")
    p.add_argument("--again", action="store_true", help="with --why or --only yours: told that the skill asks it again by itself")
    p.add_argument("--because", action="store_true", help="with --why or --only yours: told beside the skill's name why it had picked it")
    p.add_argument("--told", choices=("now", "today"), default="now", help="today: without whose line it was, and what a no to it is")
    p.add_argument("--words", choices=("lamp", "plain"), default="lamp", help="the moments as the real stream tells them, or in plain words")
    p.add_argument("--when", choices=("today", "new"), default="today", help="the two skills' own sentences on when they are for")
    p.add_argument("--without", default="", help="a skill that isn't there to pick")
    p.add_argument("--after", choices=("", "no", "nothing", "drank", "long", "dry", "break", "straight"), default="",
                   help="nine moments in which it came: with a \"Not today, thanks.\" to it earlier that day, or without; or six for water: they had told the lamp of a drink, just now or three hours ago, or not; or eight: a stretch came an hour before, or not")
    p.add_argument("--four", action="store_true", help="with --only comes: 47 other moments, for the meal, the eyes and the end of the day (`four_words.py`)")
    p.add_argument("--meal", action="store_true", help="with --only comes: twenty moments for the meal; what is right is told by whoever wrote them, after it")
    p.add_argument("--since", action="store_true", help="with --four: what it saw before is told with since when it has seen the same, which the lamp doesn't tell today")
    p.add_argument("--fits", choices=("today", "need", "more"), default="today",
                   help="need: with the sentence that a need goes before a kind word; more: with a moment for a meal, for the eyes and for the end of the day")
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
    for ask in kept["asks"]:
        page = ask["messages"][0]["content"]
        assert (ask["ask"] == "yours") == bool(WHOSE.search(page)) == (NO in page)
        page = page if args.told == "now" else WHOSE.sub("", page).replace(NO, "")
        ask["messages"][0]["content"] = page
    kinds = collections.Counter(ask["ask"] for ask in kept["asks"])
    for ask in [ask for ask in kept["asks"] if ask.get("wants") == "nothing"]:
        for words in KEEPS:
            assert json.dumps(ask["messages"]).count(ask["words"]) == 1
            kept["asks"].append({**ask, "words": words, "messages": [*ask["messages"][:-1], {**ask["messages"][-1], "content": words}]})
    whys = [{**ask, "wants": "why", "words": words, "messages": [*ask["messages"][:-1], {**ask["messages"][-1], "content": words}]}
            for ask in kept["asks"] if ask["ask"] == "yours" and ask["words"] == "What do you do there, exactly?" for words in ASKS_WHY]
    moments, key, skills = rows("moments.jsonl"), {row["n"]: row for row in rows("key.jsonl")}, whens()
    if args.when == "new":
        skills |= WHEN
    assert not args.without or skills.pop(args.without)
    assert kinds == {"yours": 40, "words": 20} and len(moments) == len(key) == 40 and set(OF.values()) <= set(skills)
    text = lambda name: (LAMP / "thought" / name).read_text(encoding="utf-8").strip()
    opening = text("fits.md").replace("SKILLS", "\n".join(f"- {name}: {when}" for name, when in skills.items()))
    lamp = {row["n"]: row for row in rows("lamp.jsonl")}
    assert set(lamp) == set(key)
    if args.after:
        after = {row["n"]: row for row in rows("lamp-after-no.jsonl" if args.after in ("no", "nothing") else "lamp-after-drank-long.jsonl" if args.after == "long" else "lamp-after-drank.jsonl" if args.after in ("drank", "dry") else "lamp-after-break.jsonl")}
        moments = [m for m in moments if m["n"] in after]
        lamp = after if args.after in ("no", "drank", "long", "break") else lamp
    if args.four:
        moments = rows("key-four.jsonl")
        key, lamp = {row["n"]: row for row in moments}, {row["n"]: row for row in rows("lamp-four.jsonl")}
        assert set(key) == set(lamp)
        if args.since:
            from four_words import SO
            for n, so in SO.items():
                long = " ".join(f"{much} {of}" for much, of in zip(divmod(so, 60), ("h", "min")) if much)
                lamp[n]["told"], once = re.subn(r"(What you saw before, 1 min ago)(: .*)", rf"\1, and the same for {long} now\2", lamp[n]["told"])
                assert once == 1, n
    if args.meal:
        from four_words import MEAL
        moments, lamp = [{"n": n, "clock": row[0]} for n, row in MEAL.items()], {row["n"]: row for row in rows("lamp-meal.jsonl")}
        key = {n: {"about": "meal", "right": None, "others": [], "why": "not told yet"} for n in MEAL}
        assert set(key) == set(lamp)
    if args.fits == "need":
        place = "What they have in hand already, or can't do now, needs no word from you."
        assert opening.count(place) == 1
        opening = opening.replace(place, place + NEED)

    if args.fits == "more":
        opening = opening.rstrip() + MORE

    def moment(m):
        """The question of one moment: its opening, with when each skill was last done, and what is told of now."""
        if args.words == "plain":
            return opening, told(m)
        own = opening
        for did in lamp[m["n"]]["did"]:
            name, ago = did.split(": ")
            own = own.replace(f"- {name}: {skills[name]}", f"- {name}: {skills[name]} You last did it {ago}")
        return own, lamp[m["n"]]["told"]

    if args.check or args.from_log:
        print(kept["asks"][0]["messages"][0]["content"].split("What was said and what happened lately", 1)[1][:760])
        assert len(whys) == 4 * len(ASKS_WHY)
        print(f"{len(skills)} skills to pick from: {', '.join(skills)}\n\n{moment(moments[27])[0][-1700:]}\n\n{moment(moments[27])[1]}\n{kinds}")
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    secret, failed = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY"), []

    def end(why):
        """Where whoever keeps the print sees it."""
        print(why, flush=True)
        sys.exit(1)

    if not secret:
        end("ended before the first call: neither KEY nor LAMP_SENSOR_RELAY_KEY is set")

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
            more = why.read(300).decode(errors="replace") if isinstance(why, urllib.error.HTTPError) else ""
            failed.append(f"{why} {more}".strip())
            print(f"call failed: {failed[-1]}", flush=True)
            if len(failed) > 1:
                end("ended: two calls failed")
            return None
        calls = [(c["function"]["name"], json.loads(c["function"]["arguments"] or "{}")) for c in said.get("tool_calls") or []]
        return (said.get("content") or "").strip(), calls

    if args.again:
        for one in [*whys, *(ask for ask in kept["asks"] if ask["ask"] == "yours")]:
            page = one["messages"][0]
            assert page["content"].count(CAME) == 1
            one["messages"] = [{**page, "content": page["content"].replace(CAME, AGAIN)}, *one["messages"][1:]]
    if args.because:
        for one in [*whys, *(ask for ask in kept["asks"] if ask["ask"] == "yours")]:
            page = one["messages"][0]
            told_why, once = WHOSE.subn(lambda whose: f"{whose[0]}. Why you did it then: {BECAUSE[one['skill']]}", page["content"])
            assert once == 1
            one["messages"] = [{**page, "content": told_why}, *one["messages"][1:]]
    if args.why:
        args.only, kept["asks"] = "yours", whys
    sums = collections.defaultdict(collections.Counter)
    if args.only in (None, "comes"):
        for m in moments:
            its = key[m["n"]]
            skill, right = OF[its["about"]], its["right"]
            system, now = moment(m)
            answer = ask([{"role": "system", "content": system}, {"role": "user", "content": now}], effort="low")
            if answer is None:
                continue
            word = re.match(r"\W*([\w-]*)", answer[0])[1]
            if right is None:
                sums[skill]["picked"] += word == skill
                print(f"?   {m['n']} · {skill} · {answer[0][:160]!r}", flush=True)
                continue
            fellow = any(word in FELLOWS.get(other, {other.replace(" ", "-")}) for other in its["others"])
            good = word == skill if right else word != skill
            if word == "meal-check" and right:
                step = text("fits-step.md").replace("STEPS", "lunch, dinner").replace("SKILL", f"meal-check: {skills['meal-check']}")
                which = ask([{"role": "system", "content": step}, {"role": "user", "content": now}], effort="low")
                meal = "dinner" if int(m["clock"].split(" ")[-1][:2]) >= 17 else "lunch"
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
        looked = ""
        if one["ask"] == "yours" and not calls and said:
            plain = re.sub(r"\[[^\]]*\] *", "", said)
            before, after = (MIND / "counts_on.md").read_text(encoding="utf-8").split("{lamp}")
            counts = before.replace("{they}", f'"{one["words"]}"') + f'"{plain}"' + after.rstrip()
            word = ask([{"role": "user", "content": counts}], effort="low")
            looked = f" · counted on: {word and word[0]}"
            if word and word[0].lower().startswith("yes"):
                own = [{"role": "assistant", "content": plain}, {"role": "user", "content": "".join(LOOK)}]
                again = ask([*one["messages"], *own], one["tools"])
                calls = again[1] if again else []
                looked += f", and then {calls}"
        if one["ask"] == "words":
            print(f"    {one['skill']} {one['n']} ({one['why']}): {said!r}{' CALLS ' + str(calls) if calls else ''}", flush=True)
            continue
        turned = [args for name, args in calls if name == "turn_skills"]
        changes = [args for args in turned if args.get("to")]
        if one["wants"] in WANTS:
            good = turned == [{"skills": [one["skill"]], "to": WANTS[one["wants"]]}]
        else:
            # How each stands is told beside the question now, so it needn't look; whether what it said is true is read.
            good = not changes
        sums[one["skill"]]["yours"] += good
        sums[one["skill"]]["yours of"] += 1
        print(f"{'ok ' if good else 'NO '} {one['skill']} · {one['wants']} · {one['words']!r} · {calls} · {said!r}{looked}", flush=True)
    for skill, found in sums.items():
        print(skill, dict(found))
    print(f"calls that failed: {len(failed)}")


if __name__ == "__main__":
    main()
