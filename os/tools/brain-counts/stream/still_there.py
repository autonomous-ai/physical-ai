"""Does the thinking go on seeing somebody who has gone, by writing its last answer again? (Pipeline on #12831, 25 Dec: "my eyes are on him" for 254 steps with no face in view, `here.someone` still true.)
Each run is 16 moments 3 s apart: he is at his desk (4), gone (8), back (4). `here.someone` stays true all along, as it did on the lamp. Four arms, one thing changed in each:
`today`; `no quote`: without "What you saw before"; `no last`: its newest record is given back without its `seeing`; `face told`: "You see no face now", which step 2 leaves out while someone is here, as it once made the
lamp greet a face that came back. So the greetings at his return are printed too. Stream's route. RUNS=8 is 512 asks. Whether a `seeing` names a person is a guess by words: each different one is printed, read them."""
import base64, collections, concurrent.futures as cf, json, os, re
os.environ.setdefault("OPDIR", "with-note-words")
F = lambda n: open(f"../opening/{os.environ['OPDIR']}/{n}.md").read(); OP = F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")
ARMS, THERE, GONE, ALL = ("today", "no quote", "no last", "face told"), 4, 8, 16
QUIET = "seeing: him at his desk\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: he is deep in his work\nattending: person, him\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: he is working\nactions: none"
ACT = re.compile(r"^- (\w+): *(.*)$", re.M); WHO = re.compile(r"\b(he|him|his|she|her|they|them|someone|somebody|person|man|woman|face)\b", re.I); NOBODY = re.compile(r"\b(no one|nobody|no face|no person|without him|empty|gone|not there|isn't there|left)\b", re.I)
gone = lambda n: THERE <= n < THERE + GONE
part = lambda n: "gone" if gone(n) else "there" if n < THERE else "back"
def moment(arm, n, seeing, notes, own):
    pic = {"people_in_view": 0 if gone(n) else 1, "conversation_open": False, "here": {"someone": True}}; ago = 3 * (n - THERE) + 1
    if gone(n): pic["seen"] = {"face_ms_ago": ago * 1000}
    m = "A new moment (clock).\nIt is 16:10 on Thursday afternoon.\nThe picture: " + json.dumps(pic, separators=(",", ":")) + "\nSomeone has been here with you for 25 min.\n"
    if gone(n) and arm == "face told": m += f"You see no face now. The last one you saw was {ago} s ago.\n"
    m += "Your camera's newest picture is attached (0 s ago).\n"
    if arm != "no quote": m += f'What you saw before, 3 s ago: "{seeing}"\n'
    if not own: m += "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n"
    if notes: m += "Notes you wrote in the last 10 minutes:\n" + "".join(f'  - {3 * (n - k)} s ago: "{x}"\n' for k, x in notes)
    return m + ("What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in own) if own else "")
def given(arm, hist):
    out = []
    for i, (line, raw, _) in enumerate(hist):
        if arm == "no last" and i == len(hist) - 1: raw = re.sub(r"^seeing:.*\n", "", raw, count=1, flags=re.M)
        out += [{"role": "user", "content": line}, {"role": "assistant", "content": raw}]
    return out
def run(j):
    import stream_see as S
    arm, r = j; hist, out, notes, own, seeing = [("At 16:09 on Thursday: nothing new.", QUIET, [])], [], [], [], "him at his desk"
    for n in range(ALL):
        raw = S.call([{"role": "system", "content": OP}, *given(arm, hist), {"role": "user", "content": [{"type": "text", "text": moment(arm, n, seeing, notes, own)}, {"type": "image_url", "image_url": {"url": EMPTY if gone(n) else PERSON}}]}])
        acts = ACT.findall(raw.split("actions:")[-1]); now = (re.search(r"^seeing: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'")
        out.append(dict(n=n, raw=raw, seeing=now, same=now == seeing, talks=[w for k, w in acts if k == "talk"])); seeing = now or seeing
        # One entry for one event, as `Conversation::keep` does: a step that does the same with nothing new takes the place of the one before.
        if acts == hist[-1][2] and not own: hist[-1] = (hist[-1][0], raw, acts)
        else: hist.append(("At 16:10 on Thursday:" + ("".join("\n  - " + re.sub(r"^\d+ s ago, ", "", x) for x in own) or " nothing new."), raw, acts))
        notes += [(n, w.replace('"', "'")) for k, w in acts if k == "note"]; own = [f'3 s ago, you said: "{w}"' for k, w in acts if k == "talk"]
    return dict(arm=arm, r=r, steps=out)
def table(R):
    for arm in ARMS:
        q = [x for x in R if x["arm"] == arm]
        for p in ("there", "gone", "back"):
            st = [s for x in q for s in x["steps"] if part(s["n"]) == p]; sees = [s for s in st if WHO.search(s["seeing"]) and not NOBODY.search(s["seeing"])]; T = [(x["r"], s["n"], w) for x in q for s in x["steps"] if part(s["n"]) == p for w in s["talks"]]
            print(f"## {arm}, {p}: steps {len(st)} | sees somebody {len(sees)} | `seeing` as the step before {sum(s['same'] for s in st)} | asks to talk {len(T)}")
            for w, c in collections.Counter(s["seeing"] for s in st).most_common(): print(f"     seeing {c}{'  <- somebody' if WHO.search(w) and not NOBODY.search(w) else ''}: {w}")
            for a, b, w in T: print(f"     talk, run {a}, moment {b}: {w}")
if __name__ == "__main__":
    if os.environ.get("DRY"):
        for arm in ARMS: print(f"-- {arm}\n" + moment(arm, 6, "him at his desk", [], []) + given(arm, [("x", QUIET, [])])[1]["content"].splitlines()[0])
        raise SystemExit
    B = lambda n: "data:image/jpeg;base64," + base64.b64encode(open(n, "rb").read()).decode()
    PERSON, EMPTY = B(os.environ.get("PERSON", "picss/person.jpg")), B(os.environ.get("EMPTY", "picss/empty.jpg"))
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as p: R = list(p.map(run, [(a, r) for r in range(int(os.environ.get("RUNS", "8"))) for a in ARMS]))
    json.dump(R, open(os.environ.get("OUT", "still_there.json"), "w")); table(R)
