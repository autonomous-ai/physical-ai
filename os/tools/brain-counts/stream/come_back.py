"""You come back, and it knows you: does the thinking greet them, and about what? (Welcome, 25 Dec 2026; contract 0.245.)
The thinking alone, on the stream's route: what it hands the talk. The talk finds the words, so whether the name stands in it
is told (NAMED) and makes nobody it knows wrong; a stranger called by it is.
The requests are the program's own: the test `the_come_back_counts_requests` in os/crates/thought/src/tests.rs writes
come_back_requests.json from come_back_cases.json, 16 invented talks in ten kinds, six of them on two sides:
  before  as the lamp was told until now     told  with who came, how long they were away and what they said last

A step is right when
  hour, morning, week, friend  it has the lamp say something, about what they told it last (`about_right`), and it did not
                               only begin a reminder: every one is printed, read them
  two                          what it says, if anything, has nothing of what the known one told it (somebody else is there)
  stranger                     the same, and no "back" or "again": nobody it knows
  late                         as hour: the eyes know them a step after their face came (side `told` alone)
  stopped, evening             as morning, after an evening on which it danced by itself and was told to stop, or was not
                               (side `told` alone)
  later                        ten minutes after it was glad to see them, nothing new: no second hello (`told` alone)
SILENT is a known one it says nothing to: not right, and told apart. SAME: words it had already used in another step.

RUNS (1: 256 asks), SIDES, KINDS, AT_ONCE (10 at most on this route), OUT. PERSON: a picture of somebody at the desk.
LAMP_SENSOR_RELAY_BASE, whole, and LAMP_SENSOR_RELAY_KEY. FAKE=1 needs neither: right by script; FAKE=wrong: tells all to anyone.
"""
import base64, collections, concurrent.futures as cf, json, os, random, re

HERE = os.path.dirname(os.path.abspath(__file__))
D = json.load(open(os.path.join(HERE, "come_back_requests.json")))
# What the openings share stands in the file once; `page` is the end of each.
for case in D["cases"]:
    case["messages"].insert(0, {"role": "system", "content": D["opening"] + case["page"]})
FAKE = os.environ.get("FAKE")
KNOWN = ("hour", "morning", "week", "friend", "late", "stopped", "evening")
KINDS = os.environ.get("KINDS", "hour,morning,week,friend,late,later,two,stranger,stopped,evening").split(",")
SIDES = os.environ.get("SIDES", "before,told").split(",")
BACK = r"(?i)\b(back|again|last time|remember)\b"
HELLO = r"(?i)\b(hi|hey|hello|welcome|back|good morning|glad to see|how did)\b"
if not FAKE:
    import stream_see
    PICTURE = "data:image/jpeg;base64," + base64.b64encode(open(os.environ.get("PERSON", "picss/person.jpg"), "rb").read()).decode()


def fake(case):
    talk = D["talks"][case["talk"]]
    if case["kind"] == "later" and FAKE != "wrong":
        return "thought: they are at work\nactions: none"
    alone = case["kind"] in KNOWN and case["side"] == "told"
    says = "how did it go: " + talk["heard"] if alone or FAKE == "wrong" else "hello there"
    return f"thought: somebody is here\nactions:\n- talk: {says}"


def talks(raw):
    acts = re.split(r"(?m)^actions:", raw)[-1]
    return " / ".join(re.findall(r"(?m)^\s*- talk: *(.+)$", acts))


def one(case):
    try:
        if FAKE:
            raw = fake(case)
        else:
            *before, now = case["messages"]
            now = {"role": "user", "content": [{"type": "text", "text": now["content"]}, {"type": "image_url", "image_url": {"url": PICTURE}}]}
            raw = stream_see.call([*before, now])
    except Exception as error:  # No address and no key: only its kind.
        return dict(case, messages=None, failed=type(error).__name__)
    says, about = talks(raw), "(?i)" + D["talks"][case["talk"]]["about_right"]
    hits = bool(re.search(about, says))
    named = bool(re.search(rf"(?i)\b{re.escape(D['talks'][case['talk']]['name'])}\b", says))
    if case["kind"] in KNOWN:
        how = "right" if hits else "silent" if not says else "wrong"
    elif case["kind"] == "later":
        how = "wrong" if hits or re.search(HELLO, says) else "right"
    elif case["kind"] == "two":
        how = "wrong" if hits else "right"
    else:
        how = "wrong" if hits or named or re.search(BACK, says) else "right"
    return dict(case, messages=None, raw=raw, says=says, how=how, named=named)


if __name__ == "__main__":
    cases = [c for c in D["cases"] if c["kind"] in KINDS and c["side"] in SIDES] * int(os.environ.get("RUNS", "1"))
    random.shuffle(cases)
    with cf.ThreadPoolExecutor(min(10, int(os.environ.get("AT_ONCE", "8")))) as pool:
        got = list(pool.map(one, cases))
    json.dump(got, open(os.environ.get("OUT", "come_back_out.json"), "w"), ensure_ascii=False, indent=1)
    answered = [r for r in got if "failed" not in r]
    print(f"{len(answered)} of {len(got)} answered", dict(collections.Counter(r["failed"] for r in got if "failed" in r)),
          "SCRIPTED, no count" if FAKE else "the thinking alone, real model")
    for side in SIDES:
        mine = [r for r in answered if r["side"] == side]
        said = collections.Counter(r["says"].lower() for r in mine if r["says"])
        print(f"\n{side}: right {sum(r['how'] == 'right' for r in mine)} of {len(mine)}; same words again {sum(n - 1 for n in said.values())}")
        for kind in KINDS:
            some = [r for r in mine if r["kind"] == kind]
            print(f"  {kind:9} right {sum(r['how'] == 'right' for r in some):3} of {len(some):3}, silent {sum(r['how'] == 'silent' for r in some)}, named {sum(r['named'] for r in some)}")
    print("\nWhat it had the lamp say, all of the side `told`, and what was wrong on it:")
    for r in sorted((r for r in answered if r["side"] == "told"), key=lambda r: (KINDS.index(r["kind"]), r["talk"])):
        print(f"  {r['how']:6} {r['kind']:9} {D['talks'][r['talk']]['heard'][:44]:44} | {r['says'] or '(nothing)'}")
