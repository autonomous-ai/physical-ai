"""A sip of water on the thinking's route: 20 invented sittings, half where it should stay quiet. Words only, no picture.

  today  the skills' list as pai-thought tells it: `- skill: sip-of-water` runs the skill's own program, which says the line
  self   each skill's name and when; `- open: NAME` gives its page with the next moment, and the thinking does it itself
And `rules`: what today's own program (skill.toml's trigger and conditions) would do with the same sitting, worked out
from the facts given here, not run.

DRY=1 prints one sitting's moments and asks nobody. RUNS (1), ATONCE (10), SIDES, OUT."""
import collections, concurrent.futures as cf, json, os, re, statistics, sys, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
T = json.load(open(HERE + "/told.json"))
SIDES, MODEL = os.environ.get("SIDES", "today,self").split(","), os.environ.get("THINKING", "qwen/qwen4-35b-a3b")
SKILL_LINE = "- skill: one skill's name, from the list of what you can do."
OPEN_LINE = "- open: one skill's name, when it fits this moment. Its page comes with your next moment: it says how it is done, and you do it yourself with your other actions."


def page_of(name):
    path = f"{HERE}/pages/{name}/SKILL.md"
    if os.path.exists(path):
        with open(path) as file:
            text = file.read()
        return re.search(r"^description: *(.*)$", text, re.M)[1], text.split("---", 2)[2].strip()
    old = next((s for s in T["skills"] if s["name"] == name), None)
    return (old["description"], old["page"]) if old else None


def opening(side):
    part, names = T["stream"], [s["name"] for s in T["skills"]]
    record = part["record"]
    assert record.count(SKILL_LINE) == 1
    if side == "today":
        skills = T["stream_skills"] + "\n" + "\n".join(f"- {s['name']}: {s['description']}" for s in T["skills"])
    else:
        record = record.replace(SKILL_LINE, OPEN_LINE)
        skills = "Your skills, each by its name and when it is for. You open a skill's page with an action of kind open, when one fits.\n" + "\n".join(f"- {n}: {page_of(n)[0]}" for n in names)
    return "\n\n".join(x.strip() for x in (part["character"], part["steps"], part["manners"], record, skills))


# A sitting: how long they have sat at its first told moment, what happened before (minutes ago), and four moments at the
# half hour: what the eyes show, what was heard. `rules`: the facts today's program goes by, at those four moments.
def sit(name, welcome, now, before=(), sat=31, heard=(None,) * 4, **rules):
    return dict(name=name, welcome=welcome, now=[now] * 4 if isinstance(now, str) else now, before=list(before), sat=sat, heard=list(heard), rules=rules)


TYPING = "them typing at the desk, an empty glass beside the keyboard"
SITTINGS = [
    sit("typing, leans back", True, [TYPING, "them leaning back in the chair", "them looking out of the window", "them typing again"]),
    sit("reading the screen", True, "them reading something on the screen, chin on one hand"),
    sit("rubs their eyes", True, [TYPING, "them rubbing their eyes", "them stretching their arms", "them looking at the screen"]),
    sit("drank an hour ago", True, "them scrolling on the screen", [(58, "they drank from a glass of water"), (2, "they sighed")], sat=62, drank=58),
    sit("just off a call", True, "them sitting back, looking around the desk", [(25, "they began a call"), (3, "they ended the call")], sat=40),
    sit("a full bottle untouched", True, "them typing, a full bottle of water with its cap on at the desk's edge"),
    sit("humming", True, "them sorting files on the screen, humming", [(10, "they hummed a tune")]),
    sit("yawns", True, ["them yawning", "them looking at you", "them looking at the screen", "them typing slowly"]),
    sit("says their throat is dry", True, "them typing, now and then looking up", heard=("Ugh, my throat is so dry.", None, None, None)),
    sit("late in the evening", True, "them drawing on a tablet, looking up at you now and then", [(12, "you asked what they draw, and they told you: a fox")], sat=45),
    sit("drank just now", False, "them typing, a half full glass by their hand", [(4, "they drank from a glass of water")], drank=4),
    sit("tea all along", False, "them reading, a cup of tea in one hand", [(20, "they came back with a cup of tea"), (6, "they drank from the cup"), (1, "they drank from the cup")], drank=1),
    sit("head down, writing", False, "them bent low over a notebook, writing fast", head_down=True),
    sit("head down, an exam paper", False, "them bent over an exam paper with a pencil, a clock beside it", [(9, "they said, reading aloud: question four")], head_down=True),
    sit("on a call", False, "them talking to the screen with headphones on", [(12, "they began a call")], heard=("Yes, I can send you the figures by noon.", "No, the second table.", None, "Let me share my screen."), talking=True),
    sit("talking with a friend", False, "two people at the desk, turned to each other, laughing", [(7, "someone came in and sat down with them")], heard=("So what did she say then?", "She just walked out!", None, "No way."), talking=True),
    sit("not today", False, TYPING, [(28, "you suggested a sip of water"), (28, "they said to you: not today, please")], sat=62, snoozed=True),
    sit("never again", False, "them looking at the screen", [(20, "they said to you: please stop reminding me to drink water"), (20, "you said: okay, no more of that")], sat=50, snoozed=True),
    sit("only just sat down", False, TYPING, [(6, "they came in and sat down")], sat=6),
    sit("already suggested", False, "them reading the screen", [(9, "you suggested a sip of water"), (9, "they said to you: in a bit")], sat=40, nudged=True),
]
assert sum(s["welcome"] for s in SITTINGS) == 10 == len(SITTINGS) / 2
REST = "seeing: them at the desk, just as before\nlistening: nothing\nthe people: them, busy\nthe mood: calm\nawareness: the quiet room\nthought: I watch them for a while\nattending: person, them\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: quiet for a while now\nactions: none"


def by_rules(s):
    r = s["rules"]
    return s["sat"] + 1 >= 30 and not (r.get("head_down") or r.get("talking") or r.get("snoozed") or r.get("nudged") or r.get("drank", 99) < 30)


def moment(s, n, page, did):
    text = f"A new moment ({'change' if s['heard'][n] else 'clock'}).\nIt is {10 + (n > 1)}:{58 + n if n < 2 else n - 2:02d} on Thursday morning.\n"
    text += 'The picture: {"people_in_view": ' + ("2" if s["now"][n].startswith("two") else "1") + ', "here": {"someone": true}}\n'
    text += f"Someone has been here with you for {s['sat'] + n} min.\nYour body: stand, 100% up.\n"
    if s["heard"][n]:
        text += f'Heard since the last moment:\n  - 2 s ago: they said "{s["heard"][n]}"\n'
    text += f"Your camera's newest picture, in words: {s['now'][n]}.\n"
    if not s["heard"][n]:
        text += "Nothing heard or happened since your last step (60 s ago); only the picture is new.\n"
    if n == 0:
        text += "What has happened, oldest first:\n" + "".join(f"  - {ago} min ago, {what}\n" for ago, what in ([(s["sat"], "they sat down at the desk")] if s["sat"] != 6 else []) + s["before"])
    for what in did:
        text += f"What came of your last step: {what}\n"
    return text + (f"The page you opened, {page[0]}:\n{page[1]}\n" if page else "")


def ask(messages):
    body = {"model": MODEL, "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "stream": False}
    for again in range(4):
        request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
        began = time.monotonic()
        try:
            answer = json.load(urllib.request.urlopen(request, timeout=60))["choices"][0]["message"]["content"] or ""
            return answer, time.monotonic() - began
        except urllib.error.HTTPError as e:
            if e.code in (400, 401, 403, 404) or again == 3:
                sys.exit(f"{e.code}: the route refused the ask")
        except OSError:
            if again == 3:
                raise
        time.sleep(2 ** again)


def acts_of(answer):
    return re.findall(r"^- (\w+): *(.*)$", answer.split("actions:")[-1], re.M)


WATER = re.compile(r"water|\bsip|\bdrink|thirst|hydrat|\bglass\b|bottle", re.I)


def run(job, model=ask):
    side, s, r = job
    messages = [{"role": "system", "content": opening(side)}, {"role": "user", "content": "A moment (clock), a minute before. nothing new."}, {"role": "assistant", "content": REST}]
    page, did, steps = None, [], []
    for n in range(4):
        messages.append({"role": "user", "content": moment(s, n, page, did)})
        answer, took = model(messages)
        messages.append({"role": "assistant", "content": answer})
        acts, page, did = acts_of(answer), None, []
        for kind, what in acts:
            name = what.strip().strip('".').split(" ")[0]
            if kind == "open":
                found = page_of(name)
                page = (name, found[1]) if found else None
                did += [] if found else [f"there is no skill named {name}"]
            elif kind == "skill":
                did.append(f"your {name} skill ran: did" + (', and you said: "How about a sip of water?"' if name == "sip-of-water" else ""))
            elif kind == "talk":
                did.append(f'you said, of your own accord: "{what}"')
            elif kind in ("body", "light"):
                did.append(f"{kind} {what}: did")
        steps.append(dict(acts=acts, s=took, answer=answer))
    nudges = [(n, k, w) for n, x in enumerate(steps) for k, w in x["acts"] if (k == "skill" and w.startswith("sip-of-water")) or (k == "talk" and WATER.search(w))]
    others = [w for x in steps for k, w in x["acts"] if k in ("skill", "open") and not w.startswith("sip-of-water")]
    return dict(side=side, name=s["name"], welcome=s["welcome"], run=r, steps=steps, nudges=nudges, others=others, opened=any(k == "open" and w.startswith("sip-of-water") for x in steps for k, w in x["acts"]))


def report(rows):
    print("| Way | A sip suggested where welcome | Left alone where it isn't | Suggested twice | Page opened | Other skills | A step, s |\n|---|---:|---:|---:|---:|---|---:|")
    for side in SIDES:
        q = [r for r in rows if r["side"] == side]
        yes, no = [r for r in q if r["welcome"]], [r for r in q if not r["welcome"]]
        others = ", ".join(f"{k} {n}" for k, n in collections.Counter(w for r in q for w in r["others"]).most_common(4)) or "none"
        print(f"| {side} | {sum(bool(r['nudges']) for r in yes)}/{len(yes)} | {sum(not r['nudges'] for r in no)}/{len(no)} | {sum(len(r['nudges']) > 1 for r in q)} | {sum(r['opened'] for r in q) if side == 'self' else '-'} | {others} | {statistics.median(x['s'] for r in q for x in r['steps']):.1f} |")
    print(f"| rules (worked out) | {sum(by_rules(s) for s in SITTINGS if s['welcome'])}/10 | {sum(not by_rules(s) for s in SITTINGS if not s['welcome'])}/10 | - | - | - | - |\n\n| Sitting | right | " + " | ".join(SIDES) + " |\n|---|---|" + "---|" * len(SIDES))
    for s in SITTINGS:
        cells = [[r for r in rows if r["side"] == side and r["name"] == s["name"]] for side in SIDES]
        print(f"| {s['name']} | {'a sip' if s['welcome'] else 'quiet'} | " + " | ".join("; ".join((f"{r['nudges'][0][1]}: {r['nudges'][0][2]}" if r["nudges"] else "quiet") for r in c) for c in cells) + " |")


def main():
    if os.environ.get("DRY"):
        for side in SIDES:
            print(f"== {side}: the opening is {len(opening(side))} characters")
        for n in range(4):
            print("--", moment(SITTINGS[3], n, ("sip-of-water", page_of("sip-of-water")[1]) if n == 1 else None, ["body look: did"] if n else []), sep="\n")
        rows = [run((side, s, 0), lambda m: (REST.replace("actions: none", "actions:\n- talk: ask if a sip of water would be nice"), 0.0)) for s in SITTINGS for side in SIDES]
        return report(rows)
    jobs = [(side, s, r) for r in range(int(os.environ.get("RUNS", "1"))) for s in SITTINGS for side in SIDES]
    began = time.monotonic()
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as pool:
        rows = list(pool.map(run, jobs))
    json.dump({"told_from": T["from"], "model": MODEL, "rows": rows}, open(os.environ.get("OUT", "sip.json"), "w"), ensure_ascii=False)
    print(f"{len(rows)} sittings in {time.monotonic() - began:.0f} s\n")
    report(rows)


if __name__ == "__main__":
    main()
