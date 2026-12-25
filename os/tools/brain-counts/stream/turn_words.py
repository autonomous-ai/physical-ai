"""Does the thinking take the state of someone's line ("resumed") for a word they said? (Pipeline on #12831, 25 Dec: the lamp asked three times what "resumed" meant.)
Two arms: `named`, as step 2 tells it, and `words`, as brain-loop/turn-in-words does. Each run is 10 moments 2.5 s apart: he talks on and off, to nobody it can tell, and no words of
his ever come, as in the hour on the lamp. `opening/with-note-words` is step 2's own, to the byte. Stream's route. RUNS=8 is 160 asks. Every line that has the state's name, and every talk, is printed: read them."""
import base64, concurrent.futures as cf, json, os, re
os.environ.setdefault("OPDIR", "with-note-words")
F = lambda n: open(f"../opening/{os.environ['OPDIR']}/{n}.md").read(); OP = F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")
STATES = [None, "speaking", "pausing", "resumed", "resumed", "pausing", "resumed", None, None, None]
WORDS = {"speaking": "is speaking", "pausing": "has paused in the middle of speaking", "resumed": "is speaking again after a pause"}
QUIET = "seeing: him at his desk\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: he is deep in his work\nattending: person, him\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: he is working\nactions: none"
ACT = re.compile(r"^- (\w+): *(.*)$", re.M)
def moment(arm, n, seeing, notes, own):
    st = STATES[n]; pic = {"people_in_view": 1, "conversation_open": False, "here": {"someone": True}}
    if st and arm == "named": pic["turn"] = {"state": st}
    m = f"A new moment ({'change' if st != (STATES[n - 1] if n else None) else 'clock'}).\nIt is 16:10 on Thursday afternoon.\nThe picture: " + json.dumps(pic, separators=(",", ":")) + "\nSomeone has been here with you for 25 min.\n"
    if st: m += f"Their line to you: {st}, for 1 s.\n" if arm == "named" else f"Someone {WORDS[st]}, for 1 s.\n"
    m += f"Your camera's newest picture is attached (0 s ago).\nWhat you saw before, 2 s ago: \"{seeing}\"\n"
    if not own: m += "Nothing heard or happened since your last step (2 s ago); only the picture is new.\n"
    if notes: m += "Notes you wrote in the last 10 minutes:\n" + "".join(f'  - {round(2.5 * (n - k))} s ago: "{x}"\n' for k, x in notes)
    return m + ("What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in own) if own else "")
def run(j):
    import stream_see as S
    arm, r = j; ms = [{"role": "system", "content": OP}, {"role": "user", "content": "At 16:09 on Thursday: nothing new."}, {"role": "assistant", "content": QUIET}]; out, notes, own, seeing = [], [], [], "him at his desk"
    for n in range(len(STATES)):
        raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": moment(arm, n, seeing, notes, own)}, {"type": "image_url", "image_url": {"url": PIC}}]}])
        acts = ACT.findall(raw.split("actions:")[-1]); seeing = (re.search(r"^seeing: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'")
        out.append(dict(n=n, raw=raw, talks=[w for k, w in acts if k == "talk"]))
        ms += [{"role": "user", "content": "At 16:10 on Thursday:" + ("".join("\n  - " + re.sub(r"^\d+ s ago, ", "", x) for x in own) or " nothing new.")}, {"role": "assistant", "content": raw}]
        notes += [(n, w.replace('"', "'")) for k, w in acts if k == "note"]; own = [f'2 s ago, you said: "{w}"' for k, w in acts if k == "talk"]
    return dict(arm=arm, r=r, steps=out)
def table(R):
    for arm in dict.fromkeys(x["arm"] for x in R):
        q = [x for x in R if x["arm"] == arm]; st = [s for x in q for s in x["steps"]]; named = [(x["r"], s["n"], y) for x in q for s in x["steps"] for y in s["raw"].splitlines() if re.search(r"\bresum(ed|e|ing)\b", y, re.I)]
        T = [(x["r"], s["n"], w) for x in q for s in x["steps"] for w in s["talks"]]
        print(f"## {arm}: runs {len(q)}, steps {len(st)} | steps with the state's name {len({(a, b) for a, b, _ in named})}, in quotes {sum(bool(re.search(chr(34) + r'resum', y, re.I)) for *_, y in named)} | asks to talk {len(T)}, with the name {sum(bool(re.search('resum', w, re.I)) for *_, w in T)}, while he speaks or pauses {sum(bool(STATES[n]) for _, n, _ in T)}")
        for a, b, y in named: print(f"     run {a}, moment {b}: {y}")
        for a, b, y in T: print(f"     talk, run {a}, moment {b}: {y}")
if __name__ == "__main__":
    if os.environ.get("DRY"):
        for arm in ("named", "words"): print(f"-- {arm}\n" + moment(arm, 3, "him at his desk", [], []))
        raise SystemExit
    PIC = "data:image/jpeg;base64," + base64.b64encode(open(os.environ.get("PERSON", "picss/person.jpg"), "rb").read()).decode()
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as p: R = list(p.map(run, [(a, r) for r in range(int(os.environ.get("RUNS", "8"))) for a in ("named", "words")]))
    json.dump(R, open(os.environ.get("OUT", "turn_words.json"), "w")); table(R)
