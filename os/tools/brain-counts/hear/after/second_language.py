#!/usr/bin/env python3
"""An hour in which the ear asked its better reader in two languages: how many lines got words by the second alone? Every line is its own comparison, so no other hour is needed.

    second_language.py [--from HH:MM] [--to HH:MM] [--own en] [--ours OURS.json] LINE | RUN     # a RUN's folder has lamp/hearing_line.jsonl(.gz)
Read in two, a line says whose words it has (`language`), and what the other made of it (`other_reading`, absent when that one had none). Numbers alone."""
import argparse, collections, datetime, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
g = argparse.ArgumentParser(); g.add_argument("--from", dest="a", default="00:00"); g.add_argument("--to", dest="z", default="24:00"); g.add_argument("--own", default="en"); g.add_argument("--ours"); g.add_argument("line")
G = g.parse_args(); p = os.path.expanduser(G.line); Z = datetime.timezone(datetime.timedelta(hours=7))
if os.path.isdir(p): p = next(q for q in (p + "/lamp/hearing_line.jsonl", p + "/lamp/hearing_line.jsonl.gz") if os.path.exists(q))
OURS = json.load(open(G.ours)) if G.ours else {}; F = {}
for h, b in rows(p):
    if b.get("final"): F[b["line"]] = (F.get(b["line"], (h["at_unix_ms"] / 1e3,))[0], b)
K = {"1.9 s and more": collections.Counter(), "shorter": collections.Counter()}
for l, (t, b) in F.items():
    if not G.a <= datetime.datetime.fromtimestamp(t, Z).strftime("%H:%M") < G.z or OURS.get(l, "nobody") not in ("nobody", "beside"): continue
    k = K["1.9 s and more" if ((b.get("sound") or {}).get("for_ms") or 0) >= 1900 else "shorter"]; k["lines"] += 1
    w, la, o = bool((b.get("words") or "").strip()), b.get("language"), b.get("other_reading")
    k["no word" if not w else "words, asked in one language alone" if not la else ("its own language, the second had none" if not o else "its own the surer of two") if la == G.own
      else ("**the second alone: none without it**" if not o else "the second the surer of two")] += 1
for n, k in K.items():
    a = k.pop("lines", 0); print(n, a, "|", " · ".join(f"{x} {c} ({100 * c / a:.0f})" for x, c in k.most_common()) if a else "")
