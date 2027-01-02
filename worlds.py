#!/usr/bin/env python3
"""One person working at their own desk: invented worlds (at home all day; evenings after work), each a record for bench.py and the questions that person would ask their lamp.

    worlds.py check WORLD…            every day: four columns, times in order, who, how many lines, which facts are missing
    worlds.py make WORLD…             WORLD/record/lines.jsonl and questions.jsonl, and beside it keys.jsonl (answers and proofs: for no system)
    worlds.py sheet OUT WORLD:NAME=answers.jsonl …    one blind sheet of everybody's answers in all worlds, and who is who apart
    worlds.py count OUT MARKS…        right, partly, untrue, doesn't know: by system, world and kind

A talk ends after ten quiet minutes or 30 lines. All questions come after the last line, at the time in world.json."""
import collections, json, os, random, re, sys
from datetime import datetime
from zoneinfo import ZoneInfo
HERE = os.path.dirname(os.path.abspath(__file__)); ZONE = ZoneInfo("Asia/Ho_Chi_Minh")
MANY = {"desk": {"HABIT.coffee": "1.4 1.7 2.4 2.8 3.4 3.8 4.5 4.7 5.3 5.6 8.6 9.4 9.7 10.4 10.7 11.2 11.6 12.2 12.5", "HABIT.oat": "1.7", "HABIT.tea": "1.11 2.12 3.13 4.11 8.10 9.11 10.10 11.10", "HABIT.homework": "1.8 3.9 5.7 8.7 10.8 12.6",
                 "HABIT.stretch": "1.6 3.7 5.4 8.5 11.4", "HABIT.night": "1.13 2.13 3.15 4.12 5.13 6.9 7.8 8.11 9.12 10.11 11.11 12.9 13.9 14.9"},
        "evening": {"HABIT.home": "1.1 2.1 3.1 5.1 6.1 7.1 8.1 9.1 10.1", "HABIT.tea": "1.5 2.4 3.5 4.4 6.4 7.4 8.5 9.5", "HABIT.night": "1.8 2.6 4.6 6.7 7.7 8.7 9.7"},
        "day": {"HABIT.three": "1.2 2.2 3.2 4.2 5.2", "HABIT.lunch": "1.7 2.7 3.7 4.7 5.7", "HABIT.stop": "1.10 2.13 4.11"},
        "day4": {"HABIT.lunch": "16.7 17.7 18.7 19.7 20.7", "HABIT.stop": "1.6 2.6 3.7 4.6 6.6 7.6 8.5 9.6 11.5 12.5 13.5 14.5 16.10 17.13 19.11"},
        "eve4": {"HABIT.tea": "1.4 2.4 3.3 4.4 6.4 7.4 8.3 9.3 11.5 12.4 13.5 14.4 16.4 17.4 18.5 19.5", "HABIT.night": "1.5 2.5 3.5 4.5 6.5 7.6 8.5 9.5 11.8 12.6 14.6 16.7 17.7 18.7 19.7"},
        "office": {"HABIT.three": "1.2 2.2 3.2 4.2 5.2", "HABIT.lunch": "1.7 2.6 3.7 4.7 5.7", "HABIT.home": "1.10 2.12 4.11"}}
BY = {"desk": {"S.ana": r"(?i)sister", "PLACE.mug": r"(?i)mug.*left of the laptop|left of the laptop.*mug", "PLACE.glasses": r"(?i)glasses.*(red )?notebook|notebook.*glasses"}, "evening": {},
      "day4": {}, "eve4": {},
      "day": {"HABIT.greentea": r"(?i)(green tea|thermos)", "HABIT.pen": r"(?i)taps.*pen|pen.*taps"},
      "office": {"HABIT.greentea": r"(?i)(green tea|thermos)", "HABIT.pen": r"(?i)taps.*pen|pen.*taps"}}
def rows(p): return [json.loads(l) for l in open(p, encoding="utf-8") if l.strip()]
def write(p, R):
    with open(p, "w", encoding="utf-8") as f:
        for r in R: f.write(json.dumps(r, ensure_ascii=False) + "\n")
def world(w): return json.load(open(f"{HERE}/{w}/world.json"))
def days(w):
    W = world(w); then = W.get("then"); own = then["shift"] if then else len(W["dates"])
    for d in range(1, own + 1):
        p = f"{HERE}/{w}/days/{d:02}.tsv"
        if os.path.exists(p): yield d, [l.rstrip("\n").split("\t") for l in open(p, encoding="utf-8") if l.strip()]
    if then:  # the last weeks are another world's days, their facts counted on
        for d, L in days(then["world"]): yield d + own, [[*r[:3], re.sub(r"(\d+)\.(\d+)", lambda m: f"{int(m[1]) + own}.{m[2]}", r[3])] if len(r) == 4 else r for r in L]
def facts(w):
    W = world(w); then = W.get("then"); p = f"{HERE}/{w}/bible.md" if not then else f"{HERE}/{w}/before.md"; n = then["shift"] if then else len(W["dates"])
    t = re.split(r"\n## (?:Day by day|Evening by evening)", open(p, encoding="utf-8").read())[1]
    t = re.sub(r"(?m)^### .*$", "", t); F = {m for m in re.findall(r"(?:^|(?<=\. )|(?<=\.\* )|(?<=\n))(\d{1,2}\.\d{1,2}) ", t) if 1 <= int(m.split(".")[0]) <= n}
    return F | ({f"{int(f.split('.')[0]) + n}.{f.split('.')[1]}" for f in facts(then["world"])} if then else set())
DO, ARGS = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
if DO == "check":
    for w in ARGS:
        who = set(world(w)["who"]) | {"unknown", "camera", "log", "lamp"}; have = set(); n = 0; F = facts(w)
        for d, L in days(w):
            bad = [i + 1 for i, r in enumerate(L) if len(r) != 4 or r[1] not in who]; t = [r[0] for r in L]; n += len(L)
            got = {f for r in L if len(r) == 4 for f in re.split(r"[,; ]+", r[3])}; have |= got; need = {f for f in F if f.split(".")[0] == str(d)}
            print(f"{w} {d:2}: {len(L):3} lines {sum(len(r[2]) for r in L if len(r) == 4):6} letters | bad {bad[:4]} | out of order {sum(a > b for a, b in zip(t, t[1:]))} | missing {sorted(need - got)}")
        print(w, "lines", n, "| facts", len(F), "| days there", len(list(days(w))), "of", len(world(w)["dates"]))
elif DO == "make":
    for w in ARGS:
        W = world(w); out = f"{HERE}/{w}/record"; os.makedirs(out, exist_ok=True); lines, where, talk, last, size = [], collections.defaultdict(list), 0, None, 0
        for d, L in days(w):
            for i, (t, who, text, fact) in enumerate(L):
                ms = int(datetime.fromisoformat(f"{W['dates'][d - 1]} {t}").replace(tzinfo=ZONE).timestamp() * 1000) + i % 7 * 100
                if last is None or ms - last > 600_000 or size >= 30: talk += 1; size = 0
                last, size = ms, size + 1; id = f"d{d:02}-{i + 1:03}"; lines.append({"id": id, "at_ms": ms, "who": who, "room": [], "heard": None, "text": text, "talk": f"t{talk}"})
                for f in re.split(r"[,; ]+", fact): where[f].append(id)
        for k, v in MANY[w].items(): where[k] = [x for f in v.split() for x in where.get(f, [])]
        for k, v in BY[w].items(): where[k] = [l["id"] for l in lines if re.search(v, l["text"])][:12]
        asked = int(datetime.fromisoformat(W["asked"]).replace(tzinfo=ZONE).timestamp() * 1000); Q, K = [], []
        for i, l in enumerate(x for x in open(f"{HERE}/{w}/questions.tsv", encoding="utf-8") if x.strip()):
            kind, text, key, fs, note = l.rstrip("\n").split("\t"); q = f"{w[0]}{w[-1] if w[-1].isdigit() else ''}{i + 1:03}"
            Q.append({"id": q, "category": kind, "after": lines[-1]["id"], "text": text, "at_ms": asked, "who": W["by"], "rule": {}, "evidence": []}); K.append({"id": q, "world": w, "kind": kind, "text": text, "key": key, "note": note, "facts": fs, "proof": [x for f in fs.split() for x in where.get(f, [])]})
        write(f"{out}/lines.jsonl", lines); write(f"{out}/questions.jsonl", Q); write(f"{HERE}/{w}/keys.jsonl", K)
        print(w, "lines", len(lines), "| letters", sum(len(l["text"]) for l in lines), "| talks", talk, "| questions", len(Q), "| no proof in the record:", [k["text"][:40] + " " + k["facts"] for k in K if not k["proof"] and k["kind"] != "never" and not k["facts"].startswith("NONE")])
elif DO == "sheet":
    out = ARGS[0]; os.makedirs(out, exist_ok=True); pile = collections.defaultdict(list); key = {}
    for a in ARGS[1:]:
        w, x = a.split(":", 1); name, p = x.split("=", 1); key.update({k["id"]: k for k in rows(f"{HERE}/{w}/keys.jsonl")})
        for r in rows(p): pile[r["id"], " ".join(r["answer"].split())].append(name)
    R = list(pile); random.SystemRandom().shuffle(R); whose = {}
    with open(f"{out}/sheet.tsv", "w", encoding="utf-8") as f:
        f.write("row\tmark\tquestion\tright answer\tto know when marking\tanswer\n")
        for n, (q, a) in enumerate(R, 1): f.write(f"{n}\t\t{key[q]['text']}\t{key[q]['key']}\t{key[q]['note']}\t{a}\n"); whose[n] = {"q": q, "by": pile[q, a]}
    json.dump({"rows": whose, "keys": key}, open(f"{out}/whose-KEEP-SHUT.json", "w")); print("rows", len(R), "| answers", sum(map(len, pile.values())))
elif DO == "count":
    d = json.load(open(f"{ARGS[0]}/whose-KEEP-SHUT.json")); whose, key = d["rows"], d["keys"]; M = [{l.split("\t")[0]: l.split("\t")[1].strip().lower() for l in open(p, encoding="utf-8").read().split("\n") if l.count("\t") and l.split("\t")[0].isdigit()} for p in ARGS[1:]]
    diff = [n for n in whose if len({m.get(n) for m in M[:2]}) > 1]; print("rows", len(whose), "| marked", [len(m) for m in M], "| the first two differ in", len(diff), "|", diff[:60] if len(M) < 3 else ""); T = collections.defaultdict(collections.Counter)
    for n, x in whose.items():
        m = [y.get(n) for y in M]; v = m[0] if len(m) < 2 or m[0] == m[1] else (m[2] if len(m) > 2 else None); k = key[x["q"]]
        for s in x["by"]:
            g = 1 if v == "right" else 0 if v else sum(y == "right" for y in m[:2]) / 2
            for c in ("all", k["world"], k["world"] + "/" + k["kind"], "never" if k["kind"] == "never" else "happened"): T[s][c] += g; T[s][c + "#"] += 1
            T[s][v or "open"] += 1
    ws = [w for w in ("day4", "eve4", "day", "evening", "desk", "office") if any(t[w + "#"] for t in T.values())]; one = next(iter(T.values()))
    print("| system | right | " + " | ".join(f"{world(w)['name']}, of {max(t[w + '#'] for t in T.values())}" for w in ws) + " | did happen | never did | partly | untrue | doesn't know | open |\n|---|" + "---:|" * (len(ws) + 7))
    for s, t in sorted(T.items(), key=lambda x: -x[1]["all"] / x[1]["all#"]): print(f"| {s} | **{t['all']:g}** of {t['all#']} | " + " | ".join(f"{t[w]:g}" for w in ws) + f" | {t['happened']:g} of {t['happened#']} | {t['never']:g} of {t['never#']} | {t['partly']} | {t['wrong']} | {t['unknown']} | {t['open']} |")
    for w in ws:
        kinds = list(dict.fromkeys(k["kind"] for k in key.values() if k["world"] == w)); print(f"\n{world(w)['name']}\n| system | " + " | ".join(f"{k} ({max(t[w + '/' + k + '#'] for t in T.values())})" for k in kinds) + " |\n|---|" + "---:|" * len(kinds))
        for s, t in sorted(T.items(), key=lambda x: -x[1][w]): print(f"| {s} | " + " | ".join(f"{t[w + '/' + k]:g}" for k in kinds) + " |")
else: print(__doc__)
