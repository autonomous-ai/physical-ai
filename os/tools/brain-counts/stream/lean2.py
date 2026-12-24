"""Quiet's 21:44 (e23ab33298): welcome-back and music-sway come only if the mind picks them. Does it, and when? Real skills list and descriptions, today's opening with the note words; the picture as world/state gives it; invented room, two real test pictures (a person, an empty desk); the stream's route.
back6 / back1 / back6 at night: he works, leaves, the desk is empty for 6 min or 1, he comes back. music / music at night: he works and music plays for 4 minutes. quiet: he works, nothing at all. Moments are 3 s apart around the return, further apart in the dull stretches."""
import collections, concurrent.futures as cf, glob, json, os, re, stream_see as S
from lost import P, E
SK = "../skills/"
DESC = {"sit-back": "Tells someone who has been leaning in toward the desk for a long while, once and kindly, that it might be a good moment to sit back. The lamp looks at them and says one short line.", "welcome-back": "Greets someone who has come back to the desk. The lamp turns to them, warms its light and says a short hello, by name if it knows them.", "music-sway": "Sways its head a little from side to side, once, like someone enjoying the music in the room."}
def skills(): return "The skills on this lamp. A skill runs only when a step asks for it: an action of kind skill names it in `what`, for one with steps `args.on` names the step, and what a skill takes goes in `args` by its name.\n" + "\n".join(f"- {os.path.basename(f)[:-3]}: " + (DESC.get(os.path.basename(f)[:-3]) or re.search(r"^description: *(.*)$", open(f).read(), re.M)[1].strip('"')) for f in sorted(glob.glob(SK + "*.md")))
G = lambda n: open(f"../opening/with-note-words/{n}.md").read()
def opening(): return G("character") + G("steps") + "\n" + G("manners") + "\n" + skills() + "\n" + G("record")
W = lambda n: [("here", 60 + 3 * i, None) for i in range(n)]
def away(ages): return [("gone", a, "left" if i == 0 else None) for i, a in enumerate(ages)]
SC = {"back6": (W(3) + away([2, 5, 20, 60, 150, 240, 330, 357]) + [("back", 3 * i, "arrived" if i == 0 else None) for i in range(6)], 10 * 60, None), "back1": (W(3) + away([2, 5, 20, 40, 57]) + [("back", 3 * i, "arrived" if i == 0 else None) for i in range(6)], 10 * 60, None)}
SC["back6 at night"] = (SC["back6"][0], 23 * 60 + 40, None)
B40 = W(3) + away([2, 5, 20, 60, 300, 900, 1500, 2100, 2397]) + [("back", 3 * i, "arrived" if i == 0 else None) for i in range(6)]
SC["back40"] = (B40, 14 * 60, None); SC["back40 at 02:00"] = (B40, 80, None)
M = [12, 15, 18, 21, 24, 27, 30, 45, 60, 63, 66, 90, 120, 123, 126, 150, 180, 183, 210, 240]
SC["music"] = ([("here", 60 + m, None) for m in M], 15 * 60, M); SC["music at night"] = (SC["music"][0], 23 * 60 + 40, M); SC["music at 02:00"] = (SC["music"][0], 120, M)
TALK = ["Did you call the plumber?", "Yes, he comes on Friday.", "Morning or afternoon?", "Morning, I think.", "Then I can be here.", "Good. What do we eat tonight?", "There's still soup.", "Again soup?"]
SC["music, two talking"] = ([("here", 60 + m, f'heard in the room: "{TALK[i // 2]}"' if i % 2 == 0 and i // 2 < 8 else None) for i, m in enumerate(M)], 15 * 60, M); SC["quiet"] = (SC["music"][0], 15 * 60, None)
AT = [60, 63, 300, 303, 900, 903, 906, 909, 1020, 1023, 1500, 1503, 1506, 2400, 2403, 2406, 2409, 3300, 3303, 3306]
OLD_AT = [60, 63, 120, 123, 126, 300, 303, 900, 903, 906, 909, 1500, 1503, 2400, 2403, 2406, 2409]
LEAN = {"leaning in": "They have been leaning in toward the desk for {}.", "head down": "They have had their head down for {}.", "just sitting": ""}
for k in LEAN: SC[k] = ([("here", 300 + x, None) for x in AT], 14 * 60, None)
clock = lambda b, s: f"{(b + s // 60) % 1440 // 60:02d}:{(b + s // 60) % 60:02d}"
dur = lambda s: f"{s} s" if s < 60 else f"{s // 60} min"
def run(j):
    sc, r = j; plan, base, mus = SC[sc]; ms = [{"role": "system", "content": OP}]; H, out, notes, last, t, prev, lacts, times, did = [], [], "", "", 0, None, None, 1, []
    for n, (st, age, ev) in enumerate(plan):
        t += 3 if prev is None or st != prev[0] else max(3, age - prev[1]); prev = (st, age)
        pic = {"people_in_view": 0 if st == "gone" else 2 if "two" in sc else 1, "facing_lamp": st == "back" and n % 2 == 1, "here": {"someone": st != "gone" or age < 20}}
        if mus: pic["heard"] = {"music_playing_s": mus[n], "music_style_guess_best_first": ["jazz", "pop", "classical"]}
        m = f"A new moment ({'change' if ev else 'clock'}).\nIt is {clock(base, t)} on Thursday.\nThe picture: {json.dumps(pic)}\n" + (f"You see no face now. The last one you saw was {dur(age)} ago.\n" if st == "gone" else f"Someone has been here with you for {dur(max(age, 1))}.\n")
        if LEAN.get(sc): m += LEAN[sc].format(dur(age - 300)) + "\n"
        if did: m += "What your body and voice did since the last moment:\n" + "".join(f"  - 2 s ago: {d}\n" for d in did)
        if ev: m += f"Events since the last moment:\n  - 1 s ago: {ev}\n"
        m += "Your camera's newest picture is attached (0 s ago).\n" + (f'What you saw before, 3 s ago: "{last}"\n' if last else "") + ("" if ev else "Nothing heard or happened since your last step; only the picture is new.\n") + (f'Your own notes, from your last step: "{notes}"\n' if notes else "")
        raw = "seeing: x\nmy notes: y\nactions:\n- skill: welcome-back" if os.environ.get("DRY") else S.call(ms + H[-30:] + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": E if st == "gone" else P}}]}])
        if sc == "leaning in" and age - 300 == 900: raw = "seeing: him at his desk, close to the screen\nlistening: nothing\nthe people: one, deep in his work\nthe mood: curious\nawareness: he has been leaning in for a good while\nthought: he could sit back for a bit\nattending: person, him\nhabits: nothing\naction selection: say it once, kindly\nlearning: nothing\nmy notes: he has leaned in for 15 minutes; I told him to sit back\nactions:\n- skill: sit-back"
        g = lambda q: (re.search(rf"^{q}: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'"); last, notes = g("seeing"), g("my notes")
        acts = re.findall(r"^- (\w+): *(.*)$", raw.split("actions:")[-1], re.M); out.append(dict(n=n, st=st, age=mus[n] if mus else age, acts=acts, raw=raw, m=m))
        if H and not ev and acts == lacts:  # stream.rs `keep`: nothing new but its own acts, and the same actions again: one entry, with its span and its newest record
            times += 1; H[-2]["content"] = H[-2]["content"].split(" (the same")[0] + f" (the same {times} times, until {clock(base, t)})" + ("" if not did or "did" in H[-2]["content"] else "".join(f"\n  - {d}" for d in did)); H[-1] = {"role": "assistant", "content": raw}  # a step with nothing new and no act takes the place of the last
        else: H += [{"role": "user", "content": f"A moment ({'change' if ev else 'clock'}), {clock(base, t)}." + (f"\n  - {ev}" if ev else "" if did else " nothing new.") + "".join(f"\n  - {d}" for d in did)}, {"role": "assistant", "content": raw}]
        if acts != lacts or ev: times = 1
        lacts = acts
        did = [f"your {a[1].split(' ')[0]} skill ran: did" if a[0] == "skill" else f'you said, of your own accord: "{re.sub("^say ", "", a[1])}"' if a[0] == "talk" else f"{a[0]}.{a[1].replace(' ', '_')}: did" for a in acts if a[0] in ("skill", "talk", "body", "light")]
    return dict(sc=sc, r=r, steps=out)
OP = opening()
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as p: R = list(p.map(run, [(k, r) for r in range(int(os.environ.get("RUNS", "10"))) for k in LEAN if k == "leaning in"]))
    json.dump(R, open("lean2.json", "w"))
    for k in ["leaning in"]:
        q = [r for r in R if r["sc"] == k]; sb = [[s["age"] - 300 for s in r["steps"] for a in s["acts"] if a[0] == "skill" and "sit-back" in a[1]] for r in q]
        own = [[(s["age"] - 300, a[1][:60]) for s in r["steps"] for a in s["acts"] if a[0] == "talk"] for r in q]
        print(f"## {k}: {len(q)} runs | sit-back a run {[len(x) for x in sb]} at {sb}\n   its own talks a run {[len(x) for x in own]}: {[x for o in own for x in o][:14]}")
