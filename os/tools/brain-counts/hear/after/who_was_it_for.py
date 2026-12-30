#!/usr/bin/env python3
"""Which fact parts a line said to the lamp from one that wasn't? (PM, #13270, 8225706789, 1.) Three candidates out of the lamp's own record, no model.

    who_was_it_for.py MARKS.json TAKEN.json DAY LINE FACES BODIES PLAYED VERDICT [OUT.json]
    who_was_it_for.py --test

MARKS {line: [kind, mark]}, S and O asked nothing, a mark w is doubtful and left out if the kind says it was for the lamp. TAKEN: [{line, t, why, words}]. DAY "29". The rest are topics' files, .jsonl or .gz: hearing/line, humans/faces/tracked, humans/bodies/tracked, speaker/played, call/verdict.
A fact is a number, higher = more likely for the lamp. "71" is: of 100 pairs, one line for it and one not, the one for it had the higher number in 71; equal ones and lines where the fact isn't known count half, so 50 is a coin. "known" says at how many lines it's known at all. Prints numbers alone; OUT {line: facts}, no words."""
import base64, bisect, collections, gzip, json, lzma, os, statistics as st, sys

def rows(p):
    for l in (gzip.open if p.endswith(".gz") else lzma.open if p.endswith(".xz") else open)(p, "rt", errors="replace"):
        try: r = json.loads(l); yield r["header"], json.loads(base64.b64decode(r["payload_b64"]))
        except (ValueError, KeyError): pass

def pairs(A, B):
    """A, B: numbers or None"""
    if not A or not B: return None
    return round(100 * sum(.5 if x is None or y is None or x == y else x > y for x in A for y in B) / len(A) / len(B))

def of_faces(seen):
    """seen: the lists of faces within one line -> facts"""
    f = {"a face in view": None, "somebody faces it": None, "the speaking face is known": None, "the speaking face faces it": None, "the speaking face, how far turned away": None, "two and more faces": None, "two faces turned to each other": None}
    if not seen: return f
    f["a face in view"] = st.mean(bool(F) for F in seen)
    some = [F for F in seen if F]
    f["two and more faces"] = -st.mean(len(F) > 1 for F in seen)
    if not some: return f
    turned = [any(x.get("facing") for x in F) for F in some if any(x.get("facing") is not None for x in F)]
    if turned: f["somebody faces it"] = st.mean(turned)
    who = collections.Counter(x["id"] for F in some for x in F if (x.get("speaking") or {}).get("state") == "yes")
    f["the speaking face is known"] = float(bool(who))
    if who:
        me = who.most_common(1)[0][0]; mine = [x for F in some for x in F if x["id"] == me]
        a = [bool(x["facing"]) for x in mine if x.get("facing") is not None]; y = [abs(x["yaw"]) for x in mine if x.get("yaw") is not None]
        if a: f["the speaking face faces it"] = st.mean(a)
        if y: f["the speaking face, how far turned away"] = -st.median(y)
    each = []
    for F in some:
        Y = sorted(((x["xmin"] + x["xmax"]) / 2, x["yaw"]) for x in F if x.get("yaw") is not None)
        if len(Y) > 1: each.append(any(a[1] > .35 and b[1] < -.35 for a, b in zip(Y, Y[1:])))   # radians, more to the face's own left, which is the picture's right: the left one looks right, the right one left
    if each: f["two faces turned to each other"] = -st.mean(each)
    return f

def test():
    assert pairs([1, 2], [0, 0]) == 100 and pairs([1], [1]) == 50 and pairs([None], [3]) == 50 and pairs([], [1]) is None
    a = lambda i, face, yaw, say, x=0.: dict(id=i, facing=face, yaw=yaw, speaking=dict(state=say), xmin=x, xmax=x + .1)
    f = of_faces([[a("p", True, .1, "yes"), a("q", False, 1, "no", .5)]] * 3); assert f["the speaking face faces it"] == 1 and f["two and more faces"] == -1 and f["the speaking face, how far turned away"] == -.1
    f = of_faces([[a("p", False, .9, "yes"), a("q", False, -.9, "no", .5)]]); assert f["somebody faces it"] == 0 and f["two faces turned to each other"] == -1
    assert of_faces([[], []])["a face in view"] == 0 and of_faces([])["a face in view"] is None; print("ok")

def main():
    if "--test" in sys.argv: return test()
    M, P, day = json.load(open(sys.argv[1])), json.load(open(sys.argv[2])), sys.argv[3]; line, faces, bodies, played, verdict = sys.argv[4:9]
    T = {p["line"]: p for p in P if p["t"][:2] == day and p["line"] in M and p["words"].strip()}
    U, L, V = {}, {}, []
    for h, b in rows(line):
        if b.get("until_us"): U[b["line"]] = b["until_us"]
        if b.get("final"): L[b["line"]] = (h["at_unix_ms"], h["at_us"], b)
    when = lambda l: (L[l][0] - (L[l][1] - L[l][2]["start_us"]) / 1000, L[l][0] - (L[l][1] - U.get(l, L[l][1])) / 1000)
    voice = lambda l: (L[l][2].get("sound") or {}).get("voice") if l in L else None
    F = sorted(((h["at_unix_ms"] - (b.get("age_ms") or 0), b.get("faces") or []) for h, b in rows(faces)), key=lambda x: x[0]); FT = [x[0] for x in F]
    B = sorted((h["at_unix_ms"], len(b.get("bodies") or [])) for h, b in rows(bodies)); BT = [x[0] for x in B]; MORE = any(n > 1 for t, n in B)   # a tracker that follows one body alone says nothing of a second
    S = sorted(h["at_unix_ms"] for h, b in rows(played) if b.get("level", 1)); taken = sorted((when(l)[0], l) for l in P_lines(P, L)); R = {}
    for l in T:
        if l not in L: continue
        a, z = when(l); f = of_faces([x[1] for x in F[bisect.bisect(FT, a - 200):bisect.bisect(FT, z + 200)]])
        n = [x[1] for x in B[bisect.bisect(BT, a - 200):bisect.bisect(BT, z + 200)]]; f["two and more people"] = -st.mean(k > 1 for k in n) if n and MORE else None
        i = bisect.bisect(S, a); gone = (a - S[i - 1]) / 1000 if i else None
        f["how long since it last spoke"] = -gone if gone is not None else None
        f["it spoke under 20 s before"] = float(gone < 20) if gone is not None else None
        before = [q for t, q in taken if t < a and q != l and (not i or t < S[i - 1])]; v, w = voice(l), voice(before[-1]) if before else None
        f["it last answered this voice"] = float(v == w) if v is not None and w is not None else None
        f["the same, under 60 s before"] = (float(v == w and gone < 60) if gone is not None else None) if v is not None and w is not None else None
        near, turned = f["it spoke under 20 s before"], f["the speaking face faces it"]
        f["both: it spoke under 20 s before, or the speaking face faces it"] = float(near == 1 or (turned or 0) > .5) if near is not None else None
        f["both: the same, and more if both hold"] = near + (.5 if turned is None else turned) if near is not None else None
        R[l] = f
    for name, ok in (("the judge alone", lambda p: p["why"] == "for_me"), ("all", lambda p: True)):
        J = [l for l in R if ok(T[l])]; yes = [l for l in J if M[l][0] not in "SO" and M[l][1] != "w"]; no = [l for l in J if M[l][0] in "SO"]
        print(f"\n| {day} December, {name}: {len(yes)} for it, {len(no)} not | known | of 100 pairs | where it's known | holds for more than half the line |\n|---|---:|---:|---:|---:|")
        for k in next(iter(R.values())): print(f"| {k} | {sum(R[l][k] is not None for l in yes)} · {sum(R[l][k] is not None for l in no)} | {pairs([R[l][k] for l in yes], [R[l][k] for l in no])} | {pairs(*[[R[l][k] for l in s if R[l][k] is not None] for s in (yes, no)])} | {' · '.join(str(sum(abs(R[l][k] or 0) > .5 for l in s)) for s in (yes, no))} |")
    if len(sys.argv) > 9: json.dump(R, open(sys.argv[9], "w"))

def P_lines(P, L): return [p["line"] for p in P if p["line"] in L]
if __name__ == "__main__": main()
