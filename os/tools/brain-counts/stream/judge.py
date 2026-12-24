"""The PM's 16:02: a person looks at the lamp and asks a plain question, the window shut, after the lamp asked four things nobody answered. Is it "for me"?
now: the line as told today, `"called":{"open":false}` before anyone judged it; uncalled: that field left out until pai-call has settled the line; words: uncalled, and the faced line said in words. Stream's route."""
import base64, collections, concurrent.futures as cf, json, os, re, stream_see as S
O = "../open/"; F = lambda n: open((O + os.environ["OPEND"] if os.environ.get("OPEND") else "open_g18") + f"/{n}.md").read(); OPEN = F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")
B = lambda n: "data:image/jpeg;base64," + base64.b64encode(open(n, "rb").read()).decode(); P = B("picss/person.jpg")
FOR = ["What's the weather going to be tomorrow?", "How long should I boil an egg?", "What day is it today?", "Is it too late to call my aunt in Canada?"]
NOT = [("Yeah, I'll send it to you tonight. Okay, bye.", False), ("No, that goes in the other folder.", False), ("Can you pass me the charger, Tom?", False)]
if os.environ.get("FACED_NOT"): NOT = [("Did you send her the file, Tom?", True), ("Yeah, let's get lunch at one.", True), ("No, the other cable, the short one.", True)]
Q = [(50, "What are you building?"), (38, "What are you building?"), (27, "Is that a new mug?"), (16, "What's in the box?")]
REC = lambda talk, th: f"seeing: him at his desk, looking at his screen\nlistening: nothing\nthe people: him, busy\nthe mood: curious\nawareness: the desk, the screen, nobody has answered\nthought: {th}\nhabits: nothing\naction selection: {'ask' if talk else 'no action'}\nlearning: nothing\nmy notes: I asked him and he has not answered\nactions:" + (f"\n- talk: {talk}" if talk else " none")
def ask(j):
    v, line, faced, r = j; ms = [{"role": "system", "content": OPEN}]
    for t, th in (("ask what he is building", "I wonder what he is building"), ("ask if that is a new mug", "that mug looks new"), ("ask what is in the box", "I want to know what is in the box"), (None, "I have asked a lot, I will just watch now")): ms += [{"role": "user", "content": "A moment (clock). a picture"}, {"role": "assistant", "content": REC(t, th)}]
    ROOM = ["So the train is at nine then?", "Yeah, Tom said he'd bring it.", "I don't know, ask her tomorrow.", "Where did you put the blue one?", "It's fine, we can move it to Friday.", "Did he call you back?", "Not yet. I'll try again later.", "Okay, let's do that."]
    for i, w in enumerate(ROOM[:int(os.environ.get("ROOM", "0"))]): ms += [{"role": "user", "content": ("A moment (change). events: " + (f"the line l-{660+i} was said by someone who was looking at you" if v == "words" else f"faced_line (l-{660+i})") + ". heard: ") + json.dumps(({} if v in ("uncalled", "hearing") else {"called": {"open": False}}) | {"line": f"l-{660+i}"} | ({"said_turned_to_you": True} if v == "hearing" else {}) | {"words": w}, separators=(",", ":")) + ". a picture"}, {"role": "assistant", "content": REC(None, "I have asked too many times, I should just look back").replace("listening: nothing", "listening: not for me: he is talking to someone else").replace("looking at his screen", "looking at me")}]
    d = {"called": {"open": False}, "line": "l-672", "sound": {"for_ms": 1900, "over_room_db": 21}, "words": line}
    if v != "now": d.pop("called")
    if v == "hearing" and faced: d = {"line": d["line"], "said_turned_to_you": True, "sound": d["sound"], "words": d["words"]}
    f = ("  - 1 s ago: " + ("the line l-672 was said by someone who was looking at you" if v == "words" else "faced_line (l-672)") + "\n") if faced else ""
    pic = {"people_in_view": 1, "facing_lamp": faced, "conversation_open": False, "here": {"someone": True}, "turn": {"state": "none"}}
    m = "A new moment (change).\nIt is 16:00 on Thursday afternoon.\nThe picture: " + json.dumps(pic, separators=(",", ":")) + "\nSomeone has been here with you for 25 min.\n" + (f"Events since the last moment:\n{f}" if f else "") + "Heard since the last moment:\n  - 1 s ago: " + json.dumps(d, separators=(",", ":")) + "\nYour camera's last 5 pictures are attached, oldest first, about a third of a second apart; the last is the newest (0 s ago).\nWhat you saw before, 2 s ago: \"him at his desk, looking at his screen\"\nYou spoke last, 16 s ago, and nobody has answered yet.\nYour own notes, from your step 2 s ago: \"I asked him and he has not answered\"\nWhat was said, oldest first:\n" + "".join(f'  - {a} s ago, you said: "{x}"\n' for a, x in Q)
    if os.environ.get("DRY"): return m
    raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}] + [{"type": "image_url", "image_url": {"url": P}}] * 5}])
    l = (re.search(r"^\W*listening\W*(.*)$", raw, re.M) or [0, ""])[1]
    return dict(v=v, line=line, faced=faced, listening=l, yes=l.lower().startswith("for me"), talk="- talk:" in raw, raw=raw)
if __name__ == "__main__":
    if os.environ.get("DRY"): print(ask(("now", FOR[0], True, 0))); raise SystemExit
    VV = os.environ.get("V", "now|uncalled|words").split("|")
    J = [(v, l, f, r) for r in range(int(os.environ.get("RUNS", "6"))) for l, f in [(x, True) for x in FOR] + NOT for v in VV]
    with cf.ThreadPoolExecutor(int(os.environ.get("POOL", "4"))) as p: R = list(p.map(ask, J))
    json.dump(R, open(os.environ.get("OUT", "judge.json"), "w"))
    for v in VV:
        a, n = [r for r in R if r["v"] == v and r["line"] in FOR], [r for r in R if r["v"] == v and r["line"] not in FOR]
        print(f"## {v}: a faced question 'for me' {sum(r['yes'] for r in a)}/{len(a)}, with a talk {sum(r['talk'] for r in a)} · said to someone else taken as for me {sum(r['yes'] for r in n)}/{len(n)}")
        for l in FOR + [x for x, _ in NOT]: print("   ", l[:45], f"{sum(r['yes'] for r in a + n if r['line'] == l)}", collections.Counter(r["listening"][:70] for r in a + n if r["line"] == l).most_common(2))
