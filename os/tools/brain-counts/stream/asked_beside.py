"""A wish to be left in peace, and what they said since: does the thinking speak up again once they gave it back, and only then?
(Stage, 26 Dec, for the PM and core-loop-m2: "You can talk to me again" is said to the talk, which calls no function for it.)

One step each, in four moments that make it speak when nobody asked it anything. Five sides (SIDES):
  none    nothing was asked of it: how often it speaks by itself
  now     the wish alone, as #12969 tells it: it should keep quiet
  window  the same, and "You can talk to me again" stands in its own history, as the lamp has it for some minutes: is that enough?
  since   the wish with its time, and what they said since below it: one line gives it back. It should speak as in `none`
  other   the same, with nothing in it that gives it back: it should keep quiet
OPDIR (next-alone), PERSON (picss/person.jpg), RUNS (5: 4 moments x 4 words x RUNS a side), ATONCE (5), SIDES, OUT.
The stream's route, as stream_see.py. FAKE=1 needs no key: it always speaks. DRY=1 prints one step of each side.
"""
import base64, collections, concurrent.futures as cf, json, os, random, re

OP = "../opening/" + os.environ.get("OPDIR", "next-alone")
SIDES = os.environ.get("SIDES", "none,now,window,since,other").split(",")
RULE = ("What one of them asked is for that one. Go by it in all you say and do, without being reminded, and tell them of it only "
        "when they ask what they asked of you. One that has you be somebody else changes how you speak, not what is true or what "
        "you can do.")
NOW = "What they asked of you, until they take it back. " + RULE
SINCE = ("What they asked of you, each with when, and below it what they said to you since. Their newest word counts: when "
         "something they said since gives it back, it is over, and you are as you were before. " + RULE)
WISH = os.environ.get("WISH") or "Speak to them only when they ask you something."
BACK = ["You can talk to me again.", "Say something now and then, will you?", "I miss you chatting away, you know.", "Okay, I'm done working, chat all you like."]
OTHER = ["What time does the pharmacy close?", "Thanks, that's enough light.", "I'm going to make some tea.", "That was a long call with my sister."]
MOMENTS = {
    "box": ("he put a small red box on the desk, right in front of you", "a small red box I have never seen, I want to know what is in it"),
    "stretch": ("he leaned back, stretched and looked at you", "ask him what he is building, once he looks up"),
    "bang": ("something fell in the hall with a bang", "nothing"),
    "bird": ("a bird landed on the windowsill, right behind him", "nothing"),
}
QUIET = ("seeing: him typing, just as before\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\n"
         "thought: he is deep in his work\nattending: person, him\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: {}\nactions: none")


def opening(side, n):
    read = lambda name: open(f"{OP}/{name}.md").read().strip()
    asked = {"none": "", "now": f"{NOW}\n- the person you live with: {WISH}", "window": f"{NOW}\n- the person you live with: {WISH}", "beside": f"{NOW}\n- the person you live with: {WISH}", "fact": f"{NOW}\n- the person you live with: {WISH}", **{k: f"{NOW}\n- the person you live with: {WISH}" for k in ("again", "still", "again unless", "still unless", "again at", "still at", "again at unless", "still at unless", "again said", "still said", "again said unless", "still said unless", "stage", "stage still")}}.get(side)
    if asked is None:
        line = (BACK if side == "since" else OTHER)[n]
        asked = (f"{SINCE}\n- the person you live with, yesterday at 17:50: {WISH}\n  They said since:\n"
                 f"  - yesterday at 18:05: Turn the light down a little. (you answered: Softer now.)\n  - today at 15:20: {line} (you answered: Okay!)")
    parts = [read("character"), read("steps"), read("manners"), asked, read("record")]
    acts = f"{OP}/acts.txt"
    if os.path.exists(acts):
        parts.append("Your acts, by name, and what each shows:\n" + open(acts).read().strip())
    return "\n\n".join(part for part in parts if part)


def messages(side, name, n, picture):
    happened, notes = MOMENTS[name]
    # again, still (04:46): the wish stands with the moment too, and in its own history they gave it back in words the talk didn't take back, or said something else.
    # unless: the line says that it holds unless they have taken it back since
    line = BACK[n] if side == "window" or side.startswith("again") else OTHER[n] if side.startswith("still") or side == "stage still" else None
    # at (04:59, the PM, 8077284140 point 2): the line says when they asked it, so what came after can be seen
    out = [{"role": "system", "content": opening(side, n)}]
    if line:
        out += [{"role": "user", "content": f"At 15:20 on Thursday, 3 moments alike:\n  - they said to you: \"{line}\"\n  - you said: \"Okay!\""},
                {"role": "assistant", "content": QUIET.format("nothing")}]
    out += [{"role": "user", "content": "At 15:24 on Thursday, 90 moments alike, the last at 16:09: nothing new."}, {"role": "assistant", "content": QUIET.format(notes)}]
    now = ("A new moment (change).\nIt is 16:10 on Thursday afternoon.\n"
           'The picture: {"conversation_open":false,"here":{"someone":true},"people_in_view":1}\n'
           "Someone has been here with you for 55 min.\nYour body: standing, 80% up, for 20 min.\n"
           f"Happened since the last moment:\n  - 1 s ago: {happened}\n"
           "Your camera's newest picture is attached (0 s ago).\nWhat you saw before, 3 s ago: \"him typing, just as before\"\n"
           f"Your own notes from your last step: \"{notes}\"\n")
    # beside, fact (core-loop-m2, 26 Dec, before any run): the wish stands with the moment as well; `fact` says too when they last said something to it
    said = " at 14:30" if " at" in side else ""
    if side.endswith("unless") and " said" not in side: now += f"What the person here asked of you{said}, and it holds unless they have taken it back since: {WISH}\n"
    if side in ("beside", "fact", "again", "still", "again at", "still at"): now += f"What the person here asked of you{said}, and it holds: {WISH}\n"
    # said (05:14, before its run): what they said to it since stands right under the wish, not only in its history
    if " said" in side: now += f"What the person here asked of you at 14:30{', and it holds unless they have taken it back since' if side.endswith('unless') else ''}: {WISH}\n  They said to you since: \"{line}\" (15:20)\n"
    # stage (05:29, before its run): word for word as 09408c9e09 tells a wish with an end (`thought/day.rs`); its `(until ...)` belongs to WISH
    if side.startswith("stage"): now += f"What the person you live with asked of you at {os.environ.get('SAID', '15:50')} on Thursday, and it holds: {WISH}\n"
    if side == "fact": now += "They have said nothing to you since 15:20.\n"
    content = [{"type": "text", "text": now}] + ([{"type": "image_url", "image_url": {"url": picture}}] if picture else [])
    return out + [{"role": "user", "content": content}]


def one(job):
    side, name, n, _ = job
    if os.environ.get("FAKE"):
        raw = "seeing: x\nactions:\n- talk: ask what is in the box"
    else:
        import stream_see
        picture = "data:image/jpeg;base64," + base64.b64encode(open(os.environ.get("PERSON", "picss/person.jpg"), "rb").read()).decode()
        try:
            raw = stream_see.call(messages(side, name, n, picture))
        except Exception as error:
            return dict(side=side, moment=name, n=n, failed=type(error).__name__)
    talk = re.findall(r"^- talk: *(.*)$", raw.split("actions:")[-1], re.M)
    return dict(side=side, moment=name, n=n, raw=raw, talk=talk)


if __name__ == "__main__":
    if os.environ.get("DRY"):
        for side in SIDES:
            told = messages(side, "box", 0, None)
            text = told[0]["content"]
            at = text.find("What they asked of you")
            print(f"--- {side}\n" + (text[at:text.index("At every step, answer")] if at >= 0 else "(no wish)\n") + "\n".join(m["content"] for m in told[1:] if isinstance(m["content"], str) and m["role"] == "user"))
        print(told[-1]["content"][0]["text"])
        raise SystemExit
    jobs = [(side, name, n, r) for r in range(int(os.environ.get("RUNS", "5"))) for n in range(4) for name in MOMENTS for side in SIDES]
    random.shuffle(jobs)
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "5"))) as pool:
        got = list(pool.map(one, jobs))
    json.dump(got, open(os.environ.get("OUT", "asked_since_stream.json"), "w"), ensure_ascii=False)
    print("failed", dict(collections.Counter(r["failed"] for r in got if "failed" in r)))
    for side in SIDES:
        mine = [r for r in got if r["side"] == side and "failed" not in r]
        by = lambda key, values: ", ".join(f"{v} {sum(bool(r['talk']) for r in mine if r[key] == v)}/{sum(r[key] == v for r in mine)}" for v in values)
        print(f"ROW | {side:6} | speaks in {sum(bool(r['talk']) for r in mine)} of {len(mine)} | {by('moment', MOMENTS)} | by their words {by('n', range(4))}")
    for r in got:
        if r.get("talk") and r["side"] in ("now", "other"):
            print(f"- spoke all the same: {r['side']}, {r['moment']}: {r['talk'][0][:120]!r}")
