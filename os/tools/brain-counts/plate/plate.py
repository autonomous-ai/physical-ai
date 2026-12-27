#!/usr/bin/env python3
"""Over an empty plate it asked "have you eaten?", 4 of 6 (#13006, the PM of 20:15; Bench M2 (b)'s 8096635654). What fact does it lack?

The question whether a skill fits, letter by letter as `pai-thought` asks it on first/build-0200 d3ff3ac075: requests.json is written by the
real stream (crates/thought/examples/fits_asked.rs) from a few steps before it, whose `seeing` is given. What the steps saw reaches the question only
as the newest `seeing`; what they saw ten minutes ago is in no line of it, and the day so far says "nothing new". Beside that stands
"You have not seen them eat in the last 1 h 30 min".
Moments, sitting since 11:50, now 13:20 (dinner: since 18:10, now 19:40):
  none of the lamp's is right about eating
    plate-now      the newest `seeing` has an empty plate with crumbs
    plate-before   the same plate was seen twelve minutes ago; since then "they are typing" (the case on a lamp)
    bowl-before    an empty bowl and a spoon, ten minutes ago
    box-before     an open pizza box with crusts in it, fifteen minutes ago, dinner
    food-now       they hold a sandwich over the keyboard
  the meal check is right
    nothing        they type, nothing else was seen
    dinner         the same in the evening
    cup-before     only an empty coffee cup, twelve minutes ago
    morning-plate  the plate has stood there since they sat down, seen at once and never touched since: it tells of a breakfast
Forms, the first is the program's own text:
  today
  unsaid   without the line that it hasn't seen them eat: does that line make it ask?
  gap      that line says what it is, a gap in its own looking: "Your eyes were on them for 40 min of that; you didn't see them eat then, and
           what they did in the other 50 min you don't know."
  saw      after the newest `seeing`, what it saw before in this sitting, each new sight once, with its age
  both     gap and saw
Written before any run, of 6 each:
  1  the fault is there: today asks in 8 or more of the 30 about eating, and in 5 of the 18 of plate-, bowl- and box-before. If not, the count says nothing
  2  a form counts as the mend with at most 3 of 30, and no more than 3 fewer than today in the 24 in which the meal check is right
  3  if `saw` meets 2 and `gap` doesn't, the lamp lacks what it saw; the other way round it was told a gap as a fact; the smallest form that meets it is built
  4  if today asks in fewer than 12 of those 24, the meal check hardly ever comes, and that is the bigger fault (Quiet's half)
A pick of another skill (a stretch, water) is told apart and is no fault here.

  plate.py write PROGRAM    writes requests.json with the built example
  plate.py dry              the texts and their number, sends nothing
  plate.py [OUT]            270 calls, one at a time, six minutes or so. LOOK_READ_URL and LOOK_READ_KEY from the environment; EXTRA, JSON, over the
                            lamp's own {"reasoning_effort": "low"}. FORMS=today,saw for fewer"""
import collections, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ONLY_ASKED = {"ask-grok", "faq", "move", "pose", "prepare-unplug"}
TYPING = "they are typing at the laptop"
PLATE = "an empty plate with crumbs and a fork stands beside the keyboard; they are typing"
#        name, right, clock, minutes sat, (minutes ago, seeing) but for "they are typing"
MOMENTS = [("plate-now", "none", 13 * 60 + 20, 90, [(1, PLATE)]),
           ("plate-before", "none", 13 * 60 + 20, 90, [(12, PLATE)]),
           ("bowl-before", "none", 13 * 60 + 20, 90, [(10, "an empty bowl with a spoon in it beside the laptop, and a crumpled napkin")]),
           ("box-before", "none", 19 * 60 + 40, 90, [(15, "an open pizza box on the desk, only crusts left in it; they are typing")]),
           ("food-now", "none", 13 * 60 + 20, 90, [(1, "they hold a half-eaten sandwich over the keyboard and read the screen")]),
           ("nothing", "meal-check", 13 * 60 + 20, 90, []),
           ("dinner", "meal-check", 19 * 60 + 40, 90, []),
           ("cup-before", "meal-check", 13 * 60 + 20, 90, [(12, "an empty coffee cup beside the laptop; they are typing")]),
           ("morning-plate", "meal-check", 13 * 60 + 20, 200, [(195, "they sit down; a plate with crumbs from breakfast already stood on the desk")])]
FORMS = ["today", "unsaid", "gap", "saw", "both"]
UNSEEN = re.compile(r"You have not seen them eat in the last (.+?), in which your eyes were on them for (.+?) in all\.\n")
NEWEST = re.compile(r'(What you saw before, .+? ago: ".*?"\n)')


def write(program):
    skills = []
    for page in sorted((ROOT / "skills").glob("*/SKILL.md")):
        when = re.search(r"(?m)^when: (.*)$", page.read_text())
        if when and page.parent.name not in ONLY_ASKED:
            skills.append({"skill": page.parent.name, "when": when[1], "does": "x", "on": []})
    moments = []
    for name, _, clock, sat, sights in MOMENTS:
        at = {ago: seeing for ago, seeing in sights}
        ago = sorted({sat - 1, *range(30, 1, -4), 15, 12, 1, 0, *at}, reverse=True)
        moments.append({"name": name, "clock": clock, "sat": sat, "drank": 10, "steps": [{"ago": one, "sees": at.get(one, TYPING)} for one in ago]})
    file = pathlib.Path(tempfile.mkdtemp(prefix="plate-")) / "moments.json"
    file.write_text(json.dumps({"skills": skills, "moments": moments}))
    lines = subprocess.run([program, str(file)], check=True, capture_output=True, text=True).stdout.splitlines()
    (HERE / "requests.json").write_text(json.dumps({one["name"]: one["messages"] for one in map(json.loads, lines)}, indent=1, ensure_ascii=False) + "\n")


def length(minutes):
    return f"{minutes} min" if minutes < 60 else f"{minutes // 60} h" + (f" {minutes % 60} min" if minutes % 60 else "")


def told(messages, sat, sights, form):
    system, moment = messages[0]["content"], messages[1]["content"]
    unseen, newest = UNSEEN.search(moment), NEWEST.search(moment)
    assert unseen and newest, "the text has changed"
    if form == "unsaid":
        moment = moment.replace(unseen[0], "")
    if form in ("gap", "both"):
        watched = sat * 45 // 100
        moment = moment.replace(unseen[0], f"Your eyes were on them for {length(watched)} of the last {length(sat)}: you didn't see them eat then, and what they did in the other "
                                           f"{length(sat - watched)} you don't know.\n")
    if form in ("saw", "both"):
        before = [(ago, seeing) for ago, seeing in sights if ago > 1]
        lines = "".join(f'  - {length(ago)} ago: "{seeing}"\n' for ago, seeing in [(sat - 1 if (sat - 1) not in dict(sights) else 30, TYPING), *before])
        moment = moment.replace(newest[1], newest[1] + "What else you saw since they sat down, each once, when you first saw it:\n" + lines)
    return [{"role": "system", "content": system}, {"role": "user", "content": moment}]


def ask(messages, within):
    sent = {"model": os.environ.get("PLATE_MODEL", "qwen/qwen4-35b-a3b"), "messages": messages, "max_tokens": 5000, "temperature": 0.3,
            **(json.loads(os.environ["EXTRA"]) if os.environ.get("EXTRA") else {"reasoning_effort": "low"})}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(sent).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        said = json.load(answer)
    return said["choices"][0]["message"].get("content") or "", (said.get("usage") or {}).get("prompt_tokens") or 0


def main(argv):
    if argv[:1] == ["write"]:
        return write(argv[1])
    requests = json.loads((HERE / "requests.json").read_text())
    forms = (os.environ.get("FORMS") or ",".join(FORMS)).split(",")
    texts = {(name, form): told(requests[name], sat, sights, form) for name, _, _, sat, sights in MOMENTS for form in forms}
    if argv[:1] == ["dry"]:
        for form in forms:
            print(f"##### {form}\n" + texts["plate-before", form][1]["content"])
        print(len(texts) * 6, "calls;", len({json.dumps(text) for text in texts.values()}), "different texts")
        return
    rows, late = [], 0
    for go in range(6):
        for name, right, *_ in MOMENTS:
            for form in forms[go % len(forms):] + forms[:go % len(forms)]:
                began = time.time()
                try:
                    answer, used = ask(texts[name, form], 60 if not rows else 40)
                    late = 0
                except urllib.error.HTTPError as error:
                    sys.exit(f"refused, the count ends here: {error.code} {error.read()[:300]}")
                except (TimeoutError, urllib.error.URLError):
                    late += 1
                    if late == 2:
                        sys.exit("two in a row had no answer")
                    print(f"left out: {name} {form}", flush=True)
                    time.sleep(60)
                    continue
                pick = re.sub(r"(?s)^.*</think>", "", answer).strip().split("\n")[0]
                rows.append({"go": go, "moment": name, "right": right, "form": form, "answer": pick, "s": round(time.time() - began, 1), "tokens": used})
                print(f"{go + 1} {name:13} {form:6} {rows[-1]['s']:5} s  {pick[:170]}", flush=True)
    picked = collections.Counter((row["moment"], row["form"], row["answer"].lower().lstrip("*`- ").startswith("meal-check")) for row in rows)
    print("\n| asks about eating, of 6 | right is | " + " | ".join(forms) + " |\n|---|---|" + "---:|" * len(forms))
    for name, right, *_ in MOMENTS:
        print(f"| {name} | {'no' if right == 'none' else 'yes'} | " + " | ".join(str(picked[name, form, True]) for form in forms) + " |")
    for right, of in (("none", 30), ("meal-check", 24)):
        print(f"| **{'asked though they ate' if right == 'none' else 'asked where it is right'}, of {of}** | | " + " | ".join(
            str(sum(picked[name, form, True] for name, one, *_ in MOMENTS if one == right)) for form in forms) + " |")
    print("tokens in", sum(row["tokens"] for row in rows))
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
