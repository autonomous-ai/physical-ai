"""Which words bring the notes back (the PM's 21:05)? Told as the lamp is late in a day: 14 earlier entries of its own, each with "learning: nothing" and no note. Invented days, stream's route, 10 at once.
Scenes: day1, day2 (five pieces of news in 12 moments), photo (he holds one photo up for 6 moments, then 6 quiet ones), quiet (12 moments, somebody comes and goes, nothing to learn).
Arms: now; mine (three kinds of note named, a place for 'today:' in the first example); q2 (Quiet 2's b5f89a0e72); both (q2's learning line and manners, my three kinds, his two example notes with my heads)."""
import collections, concurrent.futures as cf, json, os, re, day_page as D, stream_see as S
P = D.P; G = lambda d, n: open(f"../opening/{d}{n}.md").read()
now = {n: G("step1_", n) for n in ("character", "steps", "manners", "record")}; q2 = {n: G("q2/", n) for n in now}
def swap(s, a, b): assert s.count(a) == 1, (s.count(a), a); return s.replace(a, b)
kind = lambda s: next(l for l in s.splitlines() if l.startswith("- note:"))
MINE = {**now, "record": swap(swap(now["record"], kind(now["record"]), D.THREE), D.TALK, D.TALK + "- note: today: (what happened here)\n")}
BOTH = {**q2, "record": swap(swap(q2["record"], kind(q2["record"]), D.THREE.replace("one fact to keep past today.", "one thing you just learned, so that you still know it tomorrow, when my notes are long gone.")), "- note: (what he showed you, in your own words)", "- note: today: (what he showed you, in your own words)")}
V = {"now": now, "mine": MINE, "q2": q2, "both": BOTH}
if os.environ.get("Q3"):  # Quiet 2's f47d4344e8: the same words, with the four moments in manners
    q = lambda n: open(os.environ["Q3"] + f"/{n}.md").read(); V["four moments"] = {n: q(n) for n in now}
if os.environ.get("ARMS"): V = {k: V[k] for k in os.environ["ARMS"].split("|")}
Q = (None,) * 3
E = {"day1": D.E, "day2": D.E2, "photo": [("line", "Look, Lamp, this is my daughter Mia on her first day at school.", "Oh, look at that backpack!")] + [("hold", "he is holding a photo up to you", None)] * 5 + [Q] * 6,
     "quiet": [("event", "someone came into view", None), Q, Q, Q, ("event", "someone went out of view", None), Q, Q, ("event", "someone came into view", None), Q, Q, Q, Q]}
WANT = {"day1": {"job": r"job|library", "January": r"january|fourth|4", "plumber": r"plumber|tap", "fern": r"fern|plant", "Tom": r"tom\b|brother"}, "day2": {"slept": r"sle(ep|pt)", "allergy": r"allerg", "bike": r"bike", "cup": r"cup|broke", "Lyon": r"lyon"}, "photo": {"Mia": r"mia|daughter|school"}, "quiet": {}}
def rec(see, aware, act, i): return f"seeing: {see}\nlistening: nothing\nthe people: one person, busy\nthe mood: {['calm', 'curious', 'content'][i % 3]}\nawareness: {aware}\nthought: {['I wonder what he works on', 'it is cosy here', 'nothing I need to do'][i % 3]}\nattending: him\nhabits: nothing\naction selection: {'I look his way' if act else 'I stay as I am'}\nlearning: nothing\nmy notes: he is working at his desk\nactions:{act or ' none'}"
OLD = [x for i in range(14) for x in ({"role": "user", "content": f"A moment ({'clock' if i % 3 else 'change'}). " + ("" if i % 3 else "happened: something moved. ") + "a picture"}, {"role": "assistant", "content": rec("him at his desk, looking at his screen", "he is working", "\n- body: look left" if i % 3 == 0 else "", i)})]
def run(j):
    v, sc, r = j; o = V[v]; ms = [{"role": "system", "content": o["character"] + o["steps"] + "\n" + o["manners"] + "\n" + o["record"]}] + (OLD if sc != "quiet" or r % 2 else []); said, out, notes, last = [], [], "he is working at his desk", "him at his desk"
    for n, (k, x, a) in enumerate(E[sc]):
        t = 20 * n; new = k is not None and k != "hold"; pic = x if k == "hold" else "one person here, near, looking at you" if sc != "quiet" else "one person here, at the desk, looking at a screen" if n not in (4, 5, 6) else "nobody here"
        m = f"A new moment ({'change' if new else 'clock'}).\nIt is {'9' if sc == 'day2' else '18'}:{10 + t // 60} on Thursday {'morning' if sc == 'day2' else 'evening'}.\nThe picture: {pic}\n"
        if k == "event": m += f"Happened since the last moment:\n  - 1 s ago: {x}\n"
        if k == "line": m += f'Heard since the last moment:\n  - 1 s ago: {{"line":"l-{n}","said_turned_to_you":true,"words":{json.dumps(x)}}}\n'; said.append((t - 1, "he said", x))
        m += "Your camera's newest picture is attached (0 s ago).\n" + f'What you saw before, 20 s ago: "{last}"\n' + ("" if new else "Nothing heard or happened since your last step (20 s ago); only the picture is new.\n") + (f'Your own notes, from your step 20 s ago: "{notes}"\n' if notes else "") + ("What was said, oldest first:\n" + "".join(f'  - {t - at} s ago, {w}: "{y}"\n' for at, w, y in said) if said else "")
        raw = rec("x", "x", "", n) if os.environ.get("DRY") else S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": P}}]}])
        g = lambda q: (re.search(rf"^{q}: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'"); last, notes = g("seeing"), g("my notes")
        out.append(dict(n=n, k=k, learning=g("learning"), notes=re.findall(r"^- note: *(.*)$", raw.split("actions:")[-1], re.M), raw=raw)); said += [(t + 1, "you said", a)] if a else []
        ms += [{"role": "user", "content": f"A moment ({'change' if new else 'clock'})." + (f' heard: "{x}".' if k == "line" else f" happened: {x}." if k == "event" else "") + " a picture"}, {"role": "assistant", "content": raw}]
    return dict(v=v, sc=sc, r=r, steps=out)
K = lambda x: "person" if re.match("about them", x, re.I) else "keep" if re.match("to keep", x, re.I) else "misnamed" if re.match("about ", x, re.I) else "day"
def table(R):
    for sc in dict.fromkeys(r["sc"] for r in R):
        print("==", sc)
        for v in V:
            q = [r for r in R if r["v"] == v and r["sc"] == sc]; st = [(r, s) for r in q for s in r["steps"]]; N = [(s, x) for _, s in st for x in s["notes"]]; news = [s for _, s in st if s["k"] == "line"]; L = lambda s: s["learning"].lower().strip(". ") not in ("", "nothing")
            print(f"  {v:5} runs {len(q)} | news with a note {sum(bool(s['notes']) for s in news)}/{len(news)}, learned {sum(L(s) for s in news)} | no news: notes {sum(len(s['notes']) for _, s in st if s['k'] != 'line')}, learned {sum(L(s) for _, s in st if s['k'] != 'line')} of {sum(s['k'] != 'line' for _, s in st)} | runs with a day note {sum(any(K(x) in ('day', 'misnamed') for s in r['steps'] for x in s['notes']) for r in q)} | {dict(collections.Counter(K(x) for _, x in N))} | brackets {sum('(' in x or 'own words' in x for _, x in N)} | came/went {sum(bool(re.search('came (in|back)|came into|arrived|left|went|is back|is gone', x)) for _, x in N)} | {({w: sum(any(re.search(p, x, re.I) for s in r['steps'] for x in s['notes']) for r in q) for w, p in WANT[sc].items()})}")
            print("        ", [f"{n}x {x}" for x, n in collections.Counter(x[:75] for _, x in N).most_common(6)])
if __name__ == "__main__":
    n = int(os.environ.get("RUNS", "8")); J = [(v, sc, r) for r in range(n) for sc in os.environ.get("K", "day1|day2|photo|quiet").split("|") for v in V]
    if os.environ.get("DRY"): J = J[:16]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(run, J))
    json.dump(R, open(os.environ.get("OUT", "note_words.json"), "w")); table(R)
