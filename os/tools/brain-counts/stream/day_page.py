"""Why the lamp writes no page for the day (the PM's 20:49). One invented evening of 12 moments, tonight's opening, stream's route, 10 at once.
now: as it is. old line: the note the first example ended with until 23 Dec. where: the note's line says where it goes. where+slot: and the first example has a note in brackets, with nothing to copy."""
import collections, concurrent.futures as cf, json, os, re, stream_see as S
from judge import O, P
F = lambda n: open(O + f"c160385d55/{n}.md").read(); REC = F("record")
LINE = "- note: one fact to keep."; assert REC.count(LINE) == 1; TALK = "- talk: ask who is in the photo\n"; assert REC.count(TALK) == 1
WHERE = LINE + " It goes on your page of today, the only thing of today you'll still have tomorrow; my notes are gone by the next moment."
V = {"now": REC, "old line": REC.replace(TALK, TALK + "- note: they came in at 9:12\n"), "where": REC.replace(LINE, WHERE), "where+slot": REC.replace(LINE, WHERE).replace(TALK, TALK + "- note: (what happened here, if you want to have it tomorrow)\n")}
FULL = [l for l in REC.splitlines() if l.startswith("- note:")][0]; MYN = [l for l in REC.splitlines() if l.startswith("my notes: ...")][0]
THREE = '- note: one fact to keep past today. What happened today, for your page of this day: "today: " and what happened. A fact about the person themselves: "about them: " and the fact. A moment you want to remember for good, like a birthday or big news: "to keep: " and what happened; the picture you see is kept with it.'
NOMY = "\n".join(l for l in REC.replace("; my notes too", "").splitlines() if not l.startswith("my notes:"))
V2 = {"now": REC, "no my notes": NOMY, "three kinds": REC.replace(FULL, THREE), "three kinds+slot": REC.replace(FULL, THREE).replace(TALK, TALK + "- note: today: (what happened here)\n")}
if os.environ.get("SET") == "2": V = V2
if os.environ.get("SET") == "3": V = {"now": REC, "words+place": V2["three kinds+slot"], "words+both places": REC.replace(FULL, THREE).replace(TALK, TALK + "- note: today: (what happened here)\n- note: about them: (something new about the person)\n")}
E = [("event", "someone came into view and looked at you", None), ("line", "Hey Lamp, I'm home. I got the job at the library!", "You got it! That's so great!"), (None,) * 3, ("line", "I start on the fourth of January.", "The fourth! That's soon."), (None,) * 3,
     ("line", "The plumber fixed the kitchen tap this morning, finally.", "No more dripping!"), (None,) * 3, ("line", "I bought this fern for you, it goes right here.", "For me? Hello, fern!"), (None,) * 3, (None,) * 3, ("line", "My brother Tom visits on Sunday.", "Ooh, Sunday! Will I meet him?"), (None,) * 3]
E2 = [("line", "Morning, Lamp. I slept so badly.", "Oh no. Was it noisy?"), (None,) * 3, ("line", "I'm allergic to cats, and the neighbour's cat was in my kitchen!", "In your kitchen! How did it get in?"), (None,) * 3, (None,) * 3, ("line", "I sold my old bike today, for ninety euros.", "Ninety! Will you miss it?"), (None,) * 3,
      ("event", "someone knocked something off the desk, and it broke", None), ("line", "Oh no, that was my grandmother's cup.", "Oh. I'm so sorry."), (None,) * 3, ("line", "I have to give a talk in Lyon on Tuesday.", "In Lyon! What about?"), (None,) * 3]
WANT = {"job": r"job|library", "January": r"january|fourth|4", "plumber": r"plumber|tap", "fern": r"fern|plant", "Tom": r"tom\b|brother"}
if os.environ.get("EV") == "2": E, WANT = E2, {"slept": r"sle(ep|pt)", "cat allergy": r"allerg", "bike": r"bike", "cup": r"cup|broke", "Lyon": r"lyon"}
def run(j):
    v, r = j; ms = [{"role": "system", "content": F("character") + F("steps") + "\n" + F("manners") + "\n" + V[v]}]; said, out, notes, last = [], [], "", None
    for n, (k, x, a) in enumerate(E):
        t = 20 * n; new = k is not None
        m = f"A new moment ({'change' if new else 'clock'}).\nIt is {os.environ.get("HR","18")}:{10 + t // 60} on Thursday {os.environ.get('PART','evening')}.\nThe picture: one person here, near, looking at you\n"
        if k == "event": m += f"Happened since the last moment:\n  - 1 s ago: {x}\n"
        if k == "line": m += f'Heard since the last moment:\n  - 1 s ago: {{"line":"l-{n}","said_turned_to_you":true,"words":{json.dumps(x)}}}\n'; said.append((t - 1, "he said", x))
        m += "Your camera's newest picture is attached (0 s ago).\n" + (f'What you saw before, 20 s ago: "{last}"\n' if last else "") + ("" if new else "Nothing heard or happened since your last step (20 s ago); only the picture is new.\n") + (f'Your own notes, from your step 20 s ago: "{notes}"\n' if notes else "") + ("What was said, oldest first:\n" + "".join(f'  - {t - at} s ago, {w}: "{y}"\n' for at, w, y in said) if said else "")
        if os.environ.get("DRY"): print("--\n" + m) if n in (1, 2) else 0; raw = "seeing: x\nactions: none"
        else: raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": P}}]}])
        g = lambda q: (re.search(rf"^{q}: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'"); last, notes = g("seeing"), g("my notes")
        out.append(dict(n=n, new=new, learning=g("learning"), notes=re.findall(r"^- note: *(.*)$", raw.split("actions:")[-1], re.M), raw=raw)); said += [(t + 1, "you said", a)] if a else []
        ms += [{"role": "user", "content": f"A moment ({'change' if new else 'clock'})." + (f' heard: "{x}".' if k == "line" else f" happened: {x}." if new else "") + " a picture"}, {"role": "assistant", "content": raw}]
    return dict(v=v, r=r, steps=out)
def table(R):
    for v in V:
        q = [r for r in R if r["v"] == v]; N = [(s, x) for r in q for s in r["steps"] for x in s["notes"]]; ab = [x for _, x in N if x.lower().startswith("about them")]; kp = [x for _, x in N if x.lower().startswith("to keep")]; td = [x for _, x in N if x.lower().startswith("today")]; pl = [x for _, x in N if x not in ab and x not in kp]
        print(f"## {v}: runs {len(q)}, runs with a plain note {sum(any(not x.lower().startswith(('about them', 'to keep')) for s in r['steps'] for x in s['notes']) for r in q)} · notes: plain {len(pl)}, about them {len(ab)}, to keep {len(kp)}, of the plain ones 'today:' {len(td)} (runs with one {sum(any(x.lower().startswith('today') for s in r['steps'] for x in s['notes']) for r in q)}), 'about him/her' {sum(bool(re.match('about (him|her|he)', x.lower())) for _, x in N)}; at a moment with nothing new {sum(not s['new'] for s, _ in N)}; copied '9:12' or 'came in' {sum(bool(re.search('9:12|came in', x)) for x in pl)}; steps with words in learning {sum(s['learning'].lower().strip('. ') not in ('', 'nothing') for r in q for s in r['steps'])} of {12 * len(q)}")
        print("   on a page, of the runs:", {k: sum(any(re.search(w, x, re.I) for s in r["steps"] for x in s["notes"]) for r in q) for k, w in WANT.items()}, collections.Counter(x[:70] for x in pl + kp + ab).most_common(int(os.environ.get('TOP', '9'))))
if __name__ == "__main__":
    if os.environ.get("DRY"): run(("now", 0)); raise SystemExit
    J = [(v, r) for r in range(int(os.environ.get("RUNS", "10"))) for v in V]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(run, J))
    json.dump(R, open(os.environ.get("OUT", "day_page.json"), "w")); table(R)
