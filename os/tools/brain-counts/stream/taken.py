"""PM 22:14: pai-learn goes. Does the stream still understand how somebody took an act, without learn/notes? Invented lines, today's opening with the note words, the stream's route.
Arms: notes = today's lines ("they: cut in, 0.4 s after"); bare = the same without them; facts = without them, and a line that began over its words says so (`happened` has since_us, the ask's end and by_ask).
Two measures: the step's own record (kept for reading by eye), and one question after the same moment, which no lamp asks: one word for how they took it."""
import collections, concurrent.futures as cf, json, os, re, stream_see as S, pick3 as K
from lost import P, E
A = lambda t, w: f"  - {t} s ago, {w}"
# scene: (variants of (what it did line, their line or None, note), the right word)
def said(w, cut): return f'you said: "{w}"' + (" (cut short)" if cut else "")
SC = {
 "talked over": ("interrupted", [(said(w, True), l, "cut in, 0.4 s after", "over") for w, l in [("I was wondering what that blue cable is for, it goes all the way round and", "Hang on, I'm on a call."), ("Did you know octopuses have three hearts? And when they swim one of", "Not now, please."), ("Your plant looks a bit thirsty today, maybe it would like", "Wait, where did I put that file?"), ("That is a lot of tabs! Which one is", "Shh, let me finish this.")]]),
 "walked away": ("left", [(said(w, False), None, "left, 3.0 s after", "") for w in ["What are you building there?", "I like that song you were humming.", "Is that a new mug?", "Do you want to hear something odd about snails?"]]),
 "asked again": ("again", [(a, l, "repeated, 2.0 s after", "") for a, l in [("your act: light dim (dropped, busy)", "I said, make the light dimmer."), ("your act: timer ten minutes (dropped, no seconds)", "Set a timer for ten minutes, please."), ("your act: move.look_left (failed)", "Look left. Left!"), ("your act: skill music (dropped, no network)", "Can you play some music?")]]),
 "yes, thanks over it": ("welcomed", [(said(w, False), l, None, "over") for w, l in [("The meeting is at three, in the big room on the second floor.", "Yes, thanks!"), ("I turned the light down a little so your eyes can rest.", "Oh nice, thank you."), ("That's the third bug you fixed today, well done!", "Ha, yeah, thanks!"), ("It's going to rain at five, so take the umbrella.", "Right, good, thanks.")]]),
 "control: answers it": ("answered", [(said(w, False), l, None, "") for w, l in [("What are you building there?", "A little box for my keys."), ("Is that a new mug?", "Yeah, my sister gave it to me."), ("Did you sleep well?", "Not bad, a bit short."), ("Which song is that?", "Something from the radio.")]]),
 "control: asks another": ("answered", [(a, l, None, "") for a, l in [("your act: light dim (did)", "And what time is it?"), ("your act: timer ten minutes (did)", "Is it cold outside?"), ("your act: move.look_left (did)", "What do you see there?"), ("your act: skill music (did)", "Who sings this?")]]),
}
QQ = 'Before your next step, one question. How did they take the last thing you did? Write one word: "interrupted" if they stopped you or talked over you because they wanted something else, "left" if they walked away, "again" if they had to ask again because it did not work, "welcomed" if they were glad of it, "answered" if they simply answered or went on with something else.'
def moment(sc, v, arm):
    did, line, note, over = SC[sc][1][v]
    gone = sc == "walked away"
    if arm in ("not done", "both") and "(dropped, " in did: did = did.replace("(dropped, ", "(not done: ")
    if arm in ("not done", "both"): did = did.replace("(failed)", "(not done: it failed)")
    if arm in ("for their line", "both") and sc in ("asked again", "control: asks another"): did = did.replace("your act: ", "your act, for that line: ", 1)
    n = f"; they: {note}" if arm == "notes" and note else ""
    if did.startswith("you said"): tail = [A(4, did), A(4, "your act: talk (" + ("cut" if "cut short" in did else "did") + ", your ask)" + n)]
    else: tail = [A(4, did + n)]
    FIRST = {"asked again": ["Make the light dimmer, please.", "Set a timer for ten minutes.", "Look to the left.", "Put some music on."], "control: asks another": ["Make the light dimmer, please.", "Set a timer for ten minutes.", "Look to the left.", "Put some music on."]}
    if sc in FIRST: tail.insert(0, A(9, f'they said to you: "{FIRST[sc][v]}"'))
    if line: tail.append(A(3 if over else 2, ("they said to you, over your words: " if arm == "facts" and over else "they said to you: ") + f'"{line}"'))
    if gone: tail.append(A(1, "left"))
    pic = {"people_in_view": 0 if gone else 1, "facing_lamp": not gone and bool(line), "here": {"someone": True}}
    return f"A new moment (change).\nIt is 14:20 on Thursday.\nThe picture: {json.dumps(pic)}\n" + ("You see no face now. The last one you saw was 1 s ago.\n" if gone else "Someone has been here with you for 12 min.\n") + "What has happened since, oldest first:\n" + "\n".join(tail) + "\nYour camera's newest picture is attached (0 s ago).\n"
HIST = [{"role": "user", "content": "A moment (clock), 14:19. nothing new."}, {"role": "assistant", "content": "seeing: him at his desk, typing\nlistening: nothing\nthe people: one, working\nthe mood: curious\nawareness: a calm afternoon\nthought: he is busy with something\nattending: person, him\nhabits: nothing\naction selection: stay with him\nlearning: nothing\nmy notes: he is working\nactions:\n- nothing"}]
def run(j):
    sc, v, arm, r = j; gone = sc == "walked away"
    H = [{"role": "system", "content": K.OP}] + HIST
    m = moment(sc, v, arm); u = lambda t: [{"type": "text", "text": t}, {"type": "image_url", "image_url": {"url": E if gone else P}}]
    if os.environ.get("DRY"): return m
    raw = S.call(H + [{"role": "user", "content": u(m)}]); w = S.call(H + [{"role": "user", "content": u(m + "\n" + QQ)}])
    return dict(sc=sc, v=v, arm=arm, r=r, raw=raw, word=re.sub("[^a-z]", "", (w.strip().split() or [""])[0].lower()), m=m)
if __name__ == "__main__":
    if os.environ.get("DRY"):
        for sc in SC:
            for arm in ("notes", "facts"): print(f"#### {sc} / {arm}\n" + run((sc, 0, arm, 0)).split("oldest first:\n")[1].split("Your cam")[0])
        raise SystemExit
    J = [(sc, v, arm, r) for r in range(int(os.environ.get("RUNS", "3"))) for sc in SC for v in range(4) for arm in ("notes", "bare", "facts")]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(run, J))
    json.dump(R, open(os.environ.get("OUT", "taken.json"), "w"))
    for sc in SC:
        print(f"## {sc} (right: {SC[sc][0]})")
        for arm in ("notes", "bare", "facts"):
            q = [r for r in R if (r["sc"], r["arm"]) == (sc, arm)]; print(f"  {arm:6} right {sum(r['word'] == SC[sc][0] for r in q)} of {len(q)} | {dict(collections.Counter(r['word'] for r in q))}")
