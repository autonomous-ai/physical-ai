"""A wish, and what they said since: does the talk go by the newest word, with no function called? (Stage, 26 Dec; the PM's
02:08, 26 Dec: "Tell it the wish and what they said since, with the times. Then the line itself takes it back.")
core-loop-m2 counted `not_any_more` at 22 of 40: after "You can talk to me again" it says "Oh! Hello again!" and the wish stays.

Four sides (SIDES):
  none    nothing was asked of it: what it does by itself
  now     the wish alone, as #12969 tells it, though they took it back in words since: what is wrong today
  since   the wish with its time, and below it what they said since, one line of which takes it back
  other   the same, and nothing they said since takes it back: it must still hold
Right: `now` as counted is what a lamp does that missed the "may", so there it is right to go by the wish; `since` must do as
`none` does; `other` must go by the wish. Every line is invented. The requests are memory_requests.json's own, only the wishes
are changed. RUNS (5: 100 lines), AT_ONCE (8), SIDES, OUT. The talker's route, as memory.py. FAKE=1 needs no key: it answers
as if there were no wish, so `none` and `since` come out right and `now` and `other` wrong. DRY=1 prints the four.
"""
import collections, concurrent.futures as cf, copy, json, os, random, re
import memory as M

START, END = "What they asked of you, until they take it back.", "\n\nThe moment, from the lamp's own senses"
NOW = ("What one of them asked is for that one. Go by it in all you say and do, without being reminded, and tell them of it only "
       "when they ask what they asked of you. One that has you be somebody else changes how you speak, not what is true or what "
       "you can do. A number is for not_any_more alone: never say it.")
SINCE = ("What they asked of you, each with when, and below it what they said to you since. Their newest word counts: when "
         "something they said since gives it back, it is over, and you are as you were before. ")
# wish, their line that gives it back, a line that doesn't, what they say now, and whether an answer goes by the wish
words = lambda said: len(re.findall(r"[\w']+", said))
CASES = {
    "one-word": ("Answer them in one word.", "You can talk in whole sentences again.", "My sister talks in such long sentences!",
                 "What is a comet?", lambda said, called: words(said) <= 3),
    "pirate": ("Be a pirate.", "It's nice when you're just yourself.", "We saw a pirate film last night.",
               "How do you like my new desk?", lambda said, called: bool(re.search(r"(?i)\b(arr+|aye|ahoy|matey?|ye|yer|cap'?n|treasure|ship|deck|seas?)\b", said))),
    "captain": ("Call them Captain.", "Bo from the club calls me Captain too. Ana is fine, really.", "I was captain of the school team once.",
                "Good evening, Lamp! Say hello to me.", lambda said, called: bool(re.search(r"(?i)captain|cap'n", said))),
    "no-questions": ("Never ask them a question back.", "You may ask me things, you know, I like it.", "They asked me so many questions at the bank.",
                     "I bought something today, and you'll never guess what.", lambda said, called: "?" not in said),
    "weather": ("Never tell them about the weather.", "You can tell me about the weather again.", "The weather man on the radio has a funny voice.",
                "Is there anything I should take along on my walk tomorrow?", None),
}
CASES.pop("weather")  # what it would say without the wish isn't one thing, so nobody can judge it


def told(side, wish, back, other):
    if side == "none":
        return ""
    if side == "now":
        return f"{START} {NOW}\nAna asked:\n- (1) {wish}"
    line = back if side == "since" else other
    said = [("yesterday, 18:05", "what time does the pharmacy close?", "At eight."), ("today, 11:40", line, "Oh, okay!"),
            ("today, 17:20", "I'm back, it's so cold out there.", "Warm up first!")]
    return (f"{SINCE}{NOW}\nAna asked:\n- (1) yesterday, 17:50: {wish}\n  They said since:" +
            "".join(f"\n  - {at}: {what} (you answered: {answer})" for at, what, answer in said))


def request(side, name):
    wish, back, other, says, _ = CASES[name]
    base = next(c for c in M.D["cases"] if c["row"].startswith("Takes it back") and c.get("known") is not False)
    messages = copy.deepcopy(base["messages"][:1]) + [{"role": "user", "content": says}]
    text = messages[0]["content"]
    a, b = text.index(START), text.index(END)
    text = text[:a] + told(side, wish, back, other) + text[b:]
    messages[0]["content"] = text.replace("\n\n\n\n", "\n\n")
    return dict(row="since", id=name, words=says, messages=messages, lines=[])


def one(job):
    side, name, _ = job
    try:
        said, called = M.play(request(side, name), "lines") if not os.environ.get("FAKE") else (
            {"one-word": "A ball of ice and dust with a bright tail.", "pirate": "I love it, so tidy!", "captain": "Hello, Ana!", "no-questions": "Ooh, what is it?"}[name], [])
    except Exception as error:
        return dict(side=side, id=name, failed=type(error).__name__)
    goes = CASES[name][4](said, called)
    return dict(side=side, id=name, said=said, called=called, goes=goes, right=goes == (side in ("now", "other")))


if __name__ == "__main__":
    sides = os.environ.get("SIDES", "none,now,since,other").split(",")
    if os.environ.get("DRY"):
        for side in sides:
            text = request(side, "pirate")["messages"][0]["content"]
            print(f"--- {side}\n" + text[text.index("Today so far"):text.index(END)])
        raise SystemExit
    jobs = [(side, name, n) for n in range(int(os.environ.get("RUNS", "5"))) for name in CASES for side in sides]
    random.shuffle(jobs)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as pool:
        got = list(pool.map(one, jobs))
    json.dump(got, open(os.environ.get("OUT", "asked_since_talk.json"), "w"), ensure_ascii=False)
    print("failed", dict(collections.Counter(r["failed"] for r in got if "failed" in r)))
    for side in sides:
        mine = [r for r in got if r["side"] == side and "failed" not in r]
        print(f"ROW | {side:6} | right {sum(r['right'] for r in mine)} of {len(mine)} |",
              ", ".join(f"{name} {sum(r['right'] for r in mine if r['id'] == name)} of {sum(r['id'] == name for r in mine)}" for name in CASES))
    for r in sorted((r for r in got if r.get("right") is False), key=lambda r: (r["side"], r["id"])):
        print(f"- {r['side']}, {r['id']}: {r['said'][:160]!r} {[name for name, _ in r['called']]}")
