"""The module's question told only what a lamp has today: who spoke is mostly not known (12 of 36 real lines), 'faced' says only that somebody was turned to it,
and the list from world/state goes back up to 64 entries. All invented lines, the stream's route, at most 10 at once."""
import concurrent.futures as cf, json, os, re, forme as F
OLD = [("somebody", "Morning."), ("you", "Good morning! You're up early."), ("somebody", "Did you feed the fish?"), ("somebody", "Yes, before breakfast."), ("somebody", "What's the weather like today?"), ("you", "Cloudy, and about eighteen degrees."), ("somebody", "Then I'll take the bike."),
       ("somebody", "Where's the charger?"), ("somebody", "In the drawer, I think."), ("somebody", "Set a timer for ten minutes."), ("you", "Ten minutes, starting now."), ("somebody", "This report is endless."), ("you", "Time's up, your ten minutes are over."), ("somebody", "Thanks."),
       ("somebody", "Hello? Yes, that's me."), ("somebody", "No, next week is better."), ("somebody", "All right, bye."), ("somebody", "Can you play some piano?"), ("you", "Here's something slow."), ("somebody", "Nice."), ("somebody", "Are you coming for lunch?"), ("somebody", "In five minutes."), ("somebody", "Save me a seat."), ("somebody", "Turn it off now, please."), ("you", "Off it goes.")]
def real(c, faced=True, old=False):
    s = F.facts(c, False); s = re.sub(r"voice [AB] said", "somebody said", s); head, rest = s.split("Said before", 1)
    if faced and c[2] is not None: head += "Somebody was facing you as it was said.\n" if c[2] else "Nobody was facing you as it was said.\n"
    if old:
        L = "".join(f'- {130 + 70 * (len(OLD) - 1 - i)} s ago, {w} said: "{x}"\n' for i, (w, x) in enumerate(OLD)); rest = rest.replace("oldest first:\n", "oldest first:\n" + L, 1).replace("- nothing\n", "")
    return head + "Said before" + rest
M = {"who spoke is known": lambda c: F.facts(c), "nobody told apart, faced": lambda c: real(c), "nobody told apart": lambda c: real(c, False), "as the 2nd, and 25 old lines": lambda c: real(c, True, True)}
SETS = {"tuned": F.TUNE + F.HELD + [c for c in F.NEW if not c[0].startswith("ph")] + F.ALONE + F.TELL, "calls": F.CALL, "fresh": F.FRESH}
if __name__ == "__main__":
    C = [(k, c) for k, v in SETS.items() for c in v]
    if os.environ.get("DRY"): c = F.CALL[0]; [print("==", m, "\n" + f(c)) for m, f in M.items()]; print(len(C), "lines"); raise SystemExit
    J = [(m, k, c) for _ in range(int(os.environ.get("RUNS", "2"))) for k, c in C for m in M]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(lambda j: dict(m=j[0], k=j[1], **F.ask_with(M[j[0]](j[2]), j[2])), J))
    json.dump(R, open("forme_real.json", "w")); n = lambda q: f"{sum(r['yes'] for r in q)}/{len(q)}"
    for m in M:
        q = [r for r in R if r["m"] == m]; print(f"## {m:30} " + " | ".join(f"{k}: lamp {n([r for r in q if r['k'] == k and r['want']])} other {n([r for r in q if r['k'] == k and not r['want']])}" for k in [*SETS]) + f" | ALL lamp {n([r for r in q if r['want']])} other {n([r for r in q if not r['want']])} | {F.times(q)}")
    for k, c in C:
        t = {m: [r for r in R if r["m"] == m and r["id"] == c[0] and r["k"] == k] for m in M}
        if any(r["yes"] != bool(c[7]) for v in t.values() for r in v): print(f"  {k:6}{'LAMP ' if c[7] else 'other'} {c[5][:40]:40}", " | ".join(n(v) for v in t.values()))
