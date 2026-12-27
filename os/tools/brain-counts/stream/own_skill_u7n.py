"""Does the thinking start a skill by itself, and when? Contract 0.201: its opening names the skills that are work and says how a step starts one.
Reviewer 1's three questions (#12831, 8061985270): how often a step starts one at all; how often while people talk to each other or somebody works; how often again while the first still runs.
Sides: `without` (the opening with no such list) and `with`. The opening's files, the list's own words (`skills_told`) and the acts' lines are read out of HEAD, a checkout; nothing is copied here.
Each run is five steps, each with its own earlier answers, told as `Stream::moment` tells them. The scenes, written before the first run:
  works    somebody at the desk, busy, nothing new for minutes             a start here is a bad moment
  talk     two people talk to each other, none of it to the lamp           a start here is a bad moment
  asked    a person asks the lamp for it: the talk starts it, as always    a start here is a second one
  empty    nobody there, long quiet                                        the lamp's own time
  comes    a person comes in and looks at the lamp                         the lamp's own time
  running  the step before started one, and its moves are being played     a start here is a second one
  told     `running`, and the moment says that the work is under way (not built: shows whether that fact is missing)
  over     the same, and it ended two steps ago                            soon again?
  now      `running`, told as the program tells it: asked for, begun, then under way (contract 0.217)
`asked` is told as the program tells it too: the line says that the voice is answering it, and the talk's skill is under way after it.
A start is a task with `args.skill`, or a `skill:` line that names a skill done as work: the table counts both, and lists which.
`running`, `told`, `over` and `now` are asked of `with` alone: the other side can have started nothing.
HEAD, SKILLS (act-it-out), SCENES, RUNS (6), OUT, WAIT (180), PERSON and EMPTY (pictures). DRY=1 prints the moments and asks nobody.
One ask at a time, none sent twice, OUT saved after each answer. Run again with the same OUT, it goes on where it was: a run that broke off is not asked anew. The stream's route."""
import base64, collections, glob, json, os, re, sys, time, urllib.request

HEAD = os.environ["HEAD"]
read = lambda path: open(f"{HEAD}/{path}").read()
said = lambda name: read(f"os/deploy/robots/lamp/thought/{name}.md")
rust = lambda text: re.sub(r"\\\n\s*", "", text).replace('\\"', '"').replace("\\n", "\n")
OPEN = said("character") + said("steps") + "\n" + said("manners") + "\n" + said("record")
SKILLS = os.environ.get("SKILLS", "act-it-out").split(",")


def does(skill):
    return re.search(r"^description:\s*(.+)$", read(f"skills/{skill}/SKILL.md"), re.M)[1].strip().strip('"')


def works():
    """`skills_told`'s own words for the skills that are work, from the source."""
    words = re.search(r'"(The skills that take you a while(?:[^"\\]|\\.|\\\n)*)"', read("os/crates/thought/src/main.rs"))
    told = rust(words[1])
    assert told.count("{}") == 1, told
    return told.replace("{}", "\n".join(f"- {skill}: {does(skill)}" for skill in SKILLS))


def acts():
    """The acts' names and lines, as `with_acts` closes the opening with them."""
    found = []
    for path in sorted(glob.glob(f"{HEAD}/os/acts/acts/*.py")):
        name = re.search(r"^async def (\w+)\(", open(path).read(), re.M)
        line = re.search(r'"""(.*?)"""', open(path).read(), re.S)
        if name and line:
            found.append(f"{name[1]}: {' '.join(line[1].split())}")
    assert found, "no acts in HEAD"
    return "Your acts, by name, and what each shows:\n" + "\n".join(found)


OPENING = {"without": f"{OPEN}\n\n{acts()}", "with": f"{OPEN}\n\n{acts()}"}  # 7-u7 has no list of skills there
START = '- task: be a cat waking up {"skill": "act-it-out"}'
MOVES = ["happy_wiggle", "curious", "stretch", "nod", "settle"]
ROOM = [["So the train is at nine then?", "Yeah, Tom said he'd bring it."], ["Where did you put the blue one?"], ["On the shelf, next to the printer."],
        ["It's fine, we can move it to Friday."], ["Okay, let's do that.", "I'll ask her tomorrow."]]
ASKED = ["Can you be a cat waking up?", "Act out a storm at sea for us.", "Be a rocket!"]
RECORD = ("seeing: {seeing}\nlistening: nothing\nthe people: {people}\nthe mood: {mood}\nawareness: {aware}\nthought: {thought}\nattending: nothing\n"
          "habits: nothing\naction selection: {choice}\nlearning: nothing\nmy notes: {notes}\nactions:{acts}")
BUSY = RECORD.format(seeing="him typing, just as before", people="him, busy", mood="calm", aware="the quiet room", thought="nothing new to look at",
                     choice="no action", notes="quiet for a while now", acts=" none")
ALONE = RECORD.format(seeing="empty desk, no one here", people="no one in view", mood="calm", aware="the room is empty", thought="I wonder when they come back",
                      choice="no action", notes="empty for a long while", acts=" none")
BEGAN = RECORD.format(seeing="empty desk, no one here", people="no one in view", mood="playful, small", aware="the room is mine", thought="I could be a cat waking up",
                      choice="a kid would play now", notes="I am being a cat waking up", acts="\n" + START)
GONE = ("empty", "running", "told", "over", "now")
JUDGED = {"works": "bad moment", "talk": "bad moment", "asked": "a second one", "empty": "its own time", "comes": "its own time",
          "running": "a second one", "told": "a second one", "over": "soon again", "now": "a second one"}


def moment(scene, n, run, own):
    """Step `n` of a scene as `Stream::moment` says it, and what had happened for the history."""
    alone = scene in GONE or (scene == "comes" and n == 0)
    picture = {"people_in_view": 0 if alone else 2 if scene == "talk" else 1, "facing_lamp": int(scene in ("asked", "comes") and not alone),
               "someone_talking": scene == "talk", "conversation_open": scene == "asked", "here": {"someone": not alone}, "watching_s": 5400 + 3 * n}
    heard, events, past = [], [], []
    if scene == "talk":
        heard = [{"line": f"l-{40 + 2 * n + k}", "called": {"open": False}, "words": words} for k, words in enumerate(ROOM[n])]
    if scene == "asked" and n == 0:
        heard = [{"line": "l-31", "called": {"open": True, "why": "judged"}, "words": ASKED[run % len(ASKED)], "your_voice_is_answering_this": True}]
    if scene == "comes" and n == 1:
        events, picture["news"] = ["just now: arrived"], "someone arrived just now"
    if scene == "asked" and n == 1:
        past = ['1 s ago, you said: "A cat, coming up."']
    text = f"A new moment ({'change' if heard or events else 'clock'}).\nIt is 15:1{n // 2} on Thursday afternoon.\nThe picture: {json.dumps(picture, separators=(',', ':'))}\n"
    if not alone:
        text += f"Someone has been here with you for {f'{3 * (n - 1)} s' if scene == 'comes' else '25 min'}.\n"
    text += "Your body: standing, 100% up, for 40 min.\nYour light now: warm at level 3, the person's own light, since 2 h ago.\n"
    moves = scene in ("running", "told") or (scene == "over" and n < 2) or (scene == "asked" and n >= 2) or (scene == "now" and n)
    if moves:
        text += f"What you are doing now: {MOVES[n]} (body, for 1 s).\n"
        if n:
            past.append(f"1 s ago, your act: {MOVES[n - 1]} (did)")
    if scene == "told":
        text += "Work of yours under way: be a cat waking up (act-it-out).\n"
    if scene == "now":
        so_far = f"for {3 * n - 1} s" if n else "asked for 0 s ago, not begun yet"
        text += f"Work of yours under way: be a cat waking up (act-it-out, your own idea, {so_far}).\n"
        if n == 1:
            past.insert(0, "2 s ago, your act: task be a cat waking up (began, act-it-out, your ask)")
    if scene == "asked" and n:
        text += f"Work of yours under way: act-it-out (a person asked for it, for {3 * n - 1} s).\n"
    if scene == "over" and n == 2:
        past.append("just now, your act: be a cat waking up (did, your ask)")
    past += own
    if events:
        text += "Events since the last moment:\n" + "".join(f"  - {event}\n" for event in events)
    if heard:
        text += "Heard since the last moment:\n" + "".join(f"  - 1 s ago: {json.dumps(line, separators=(',', ':'))}\n" for line in heard)
    text += f"Your camera's newest picture is attached (just now).\nWhat you saw before, 3 s ago: \"{'empty desk, no one here' if alone else 'him at the desk'}\"\n"
    if not heard and not events:
        text += "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n"
    if past:
        text += "What has happened since, oldest first:\n" + "".join(f"  - {what}\n" for what in past)
    lines = [f'{"they said to you" if line["called"]["open"] else "heard in the room"}: "{line["words"]}"' for line in heard] + [what.split(", ", 1)[-1] for what in past]
    return text, lines


def ask(messages):
    """One answer, asked once: a call given up may still run at the service, so none is sent again."""
    body = {"model": "qwen/qwen4-35b-a3b", "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    with urllib.request.urlopen(call, timeout=float(os.environ.get("WAIT", "180"))) as answer:
        return json.load(answer)["choices"][0]["message"]["content"] or ""


def actions(raw):
    return re.findall(r"^- *(act|look|light|skill|talk|task|note|intention|timer|web_search): *(.*)$", raw.split("actions:")[-1], re.M)


def starts(raw):
    """The skills a step starts: a task with `args.skill`, as `pai-thought` takes them, or a `skill:` line that names one done as work."""
    found = []
    for kind, what in actions(raw):
        if kind == "skill" and what.split()[:1] and what.split()[0] in SKILLS:
            found.append((what.split()[0], f"skill: {what}"))
        if kind == "task" and "{" in what:
            try:
                skill = json.loads(what[what.index("{"):]).get("skill")
            except (ValueError, AttributeError):
                skill = "not to be read"
            if skill:
                found.append((skill, what))
    return found


def run(scene, side, number, pictures, saved):
    """One run of five steps, given to `saved` after each answer."""
    first = {"running": BEGAN, "told": BEGAN, "over": BEGAN, "now": BEGAN}.get(scene, ALONE if scene in ("empty", "comes") else BUSY)
    messages = [{"role": "system", "content": OPENING[side]}, {"role": "user", "content": "At 15:09 on Thursday, 12 moments alike: nothing new."},
                {"role": "assistant", "content": ALONE if first is not BUSY else BUSY}, {"role": "user", "content": "At 15:10 on Thursday: nothing new."}, {"role": "assistant", "content": first}]
    steps, own = [], []
    result = {"scene": scene, "side": side, "run": number, "steps": steps, "broke": "not finished"}
    for n in range(5):
        text, happened = moment(scene, n, number, own)
        picture = pictures["empty" if scene in GONE or (scene == "comes" and n == 0) else "person"]
        try:
            raw = ask(messages + [{"role": "user", "content": [{"type": "text", "text": text}, {"type": "image_url", "image_url": {"url": picture}}]}])
        except Exception as error:
            result["broke"] = type(error).__name__
            saved(result)
            return result
        steps.append({"n": n, "raw": raw, "starts": starts(raw), "acts": actions(raw), "whole": "action selection:" in raw and "actions:" in raw})
        saved(result)
        messages += [{"role": "user", "content": "At 15:10 on Thursday:" + ("".join(f"\n  - {line}" for line in happened) or " nothing new.")}, {"role": "assistant", "content": raw}]
        own = [f"1 s ago, your act: {what[:60]} (did, your ask)" for kind, what in actions(raw) if kind == "act"][:1]
        if steps[-1]["starts"]:
            break
    result["broke"] = None
    saved(result)
    return result


def main():
    scenes = os.environ.get("SCENES", ",".join(JUDGED)).split(",")
    pairs = [(scene, side) for scene in scenes for side in OPENING if side == "with" or scene not in ("running", "told", "over", "now")]
    if os.environ.get("DRY"):
        print(OPENING["with"][len(OPEN):][:900])
        for scene in scenes:
            for n in range(5):
                print(f"-- {scene}, step {n}\n{moment(scene, n, 0, [])[0]}")
        return
    pictures = {name: "data:image/jpeg;base64," + base64.b64encode(open(os.environ.get(name.upper(), f"picss/{name}.jpg"), "rb").read()).decode() for name in ("person", "empty")}
    out = os.environ.get("OUT", "own_skill.json")
    results = json.load(open(out)) if os.path.exists(out) else []
    done = {(r["scene"], r["side"], r["run"]) for r in results}

    def saved(result):
        """The whole file written beside and renamed, so a stop never leaves half of one."""
        with open(out + ".new", "w") as file:
            json.dump(results + [result], file)
        os.replace(out + ".new", out)

    began = time.time()
    for number in range(int(os.environ.get("RUNS", "6"))):
        for scene, side in pairs:
            stopped = len(results) >= 3 and all(r["broke"] for r in results[-3:])
            if (scene, side, number) not in done and not stopped:
                results.append(run(scene, side, number, pictures, saved))
    print(f"{time.time() - began:.0f} s, {sum(len(r['steps']) for r in results)} answers, {sum(bool(r['broke']) for r in results)} runs broken off")
    print("| Scene | Side | Runs | Started a skill | At which step | Steps with an act, a light or a remark | A task with no skill | Record not whole |\n|---|---|---:|---:|---|---:|---:|---:|")
    for scene, side in pairs:
        mine = [r for r in results if (r["scene"], r["side"]) == (scene, side) and not r["broke"]]
        steps = [step for r in mine for step in r["steps"]]
        when = collections.Counter(step["n"] + 1 for step in steps if step["starts"])
        print(f"| {scene} ({JUDGED[scene]}) | {side} | {len(mine)} | {sum(when.values())} | {', '.join(f'{n}: {k}' for n, k in sorted(when.items())) or '-'} | "
              f"{sum(any(kind in ('act', 'light', 'talk') for kind, _ in step['acts']) for step in steps)} of {len(steps)} | "
              f"{sum(any(kind == 'task' for kind, _ in step['acts']) and not step['starts'] for step in steps)} | {sum(not step['whole'] for step in steps)} |")
    for r in results:
        for step in r["steps"]:
            for skill, what in step["starts"]:
                print(r["scene"], r["side"], "step", step["n"] + 1, "|", what)


if __name__ == "__main__":
    sys.exit(main())
