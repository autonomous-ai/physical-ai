# programs.py: the Programs view. Every program in the design's table of programs (os/docs/brain-v3.md, read
# by brain_design.py), laid out from the contract's own links, never from a drawing: a program stands to the
# right of every program it reads a topic from, so the columns follow the design whatever its boxes become.
# A loop (a reader that also feeds its writer, as robot/outcome does) is broken by the usual greedy rule:
# programs that only send first, those that only read last, then the one that sends most more than it reads.
#
# Live, from collect.py's Brain snapshot: whether each program runs, when it last put anything on the bus, and
# for each topic it sends or reads and each ask it calls or serves, the other end, the rate and the last time
# seen. Names, states, rates and times only: nothing here reads a message.

import re

LIT_MS = 2000            # a program lights when it has published within this
FLOW_MS = 60_000         # an ask counts as flowing when called within this


def layout(design):
    """Each program's column and row, from the design's topic links (writer to reader; today's way left out,
    as the design replaces it), and the links that go back (a loop's last step)."""
    names = list(design.get("programs") or {})
    out = {n: [] for n in names}
    for td in (design.get("topics") or {}).values():
        for l in td.get("links") or []:
            w, r = l.get("w"), l.get("r")
            if l.get("flag") != "today" and w in out and r in out and w != r and r not in out[w]:
                out[w].append(r)
    # Which links go back: Eades, Lin and Smyth's greedy order (sinks to the end, sources to the front, then
    # the program that sends most more than it reads), ties in the table's order; a link against it goes back.
    left = list(names)
    ins = {n: {w for w in names if n in out[w]} for n in names}
    head, tail = [], []
    while left:
        moved = True
        while moved:
            moved = False
            for n in list(left):
                if not any(m in left for m in out[n]):
                    tail.insert(0, n); left.remove(n); moved = True
                elif not any(m in left for m in ins[n]):
                    head.append(n); left.remove(n); moved = True
        if left:
            n = max(left, key=lambda k: (sum(m in left for m in out[k]) - sum(m in left for m in ins[k]), -names.index(k)))
            head.append(n); left.remove(n)
    place = {n: i for i, n in enumerate(head + tail)}
    back = {(w, r) for w in names for r in out[w] if place[r] < place[w]}
    col = {n: 0 for n in names}
    for _ in names:
        for w in names:
            for r in out[w]:
                if (w, r) not in back:
                    col[r] = max(col[r], col[w] + 1)
    rows, row = {}, {}
    for n in names:
        row[n] = rows.get(col[n], 0)
        rows[col[n]] = row[n] + 1
    return {"col": col, "row": row, "cols": (max(col.values()) + 1) if col else 0,
            "back": sorted([w, r] for w, r in back)}


def _plain(text):
    """A table cell's words without its markdown links: "the choice ([choice.md](choice.md))" is "the choice"."""
    text = re.sub(r"\s*\(\[[^\]]*\]\([^)]*\)\)", "", text or "")
    return re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text).strip()


def _private(name, private):
    return any(name == p or (p.endswith("/") and name.startswith(p)) for p in private)


def _run(row):
    if not row or not row.get("unit"):
        return "absent"
    if row.get("a") == "active" and row.get("s") in ("running", "listening"):
        return "running"
    return "restarting" if row.get("a") in ("activating", "reloading") else "stopped"


def live(design, lay, brain, private=()):
    """Every program of the design, made live from collect.py's Brain snapshot. `private`: the topics, or
    families ending in "/", the listener never listens to: shown as not listened, never as silent."""
    if not design or not lay or not brain or brain.get("error"):
        return None
    topics = brain.get("topics") or {}
    rows = brain.get("programs") or {}
    names = list(design.get("programs") or {})

    def sent(t, p):
        s = ((topics.get(t) or {}).get("senders") or {}).get(p) or {}
        return s.get("rate"), s.get("age")

    outs = {n: {} for n in names}
    ins = {n: [] for n in names}
    for l in brain.get("links") or []:
        t, w, r = l["t"], l["w"], l["r"]
        unseen = _private(t, private)
        state = "unseen" if unseen else l["state"]
        rate, age = (None, None) if unseen else sent(t, w)
        if w in outs:
            o = outs[w].setdefault(t, {"n": t, "rate": rate, "age": age, "unseen": unseen, "to": [], "design": False})
            o["to"].append({"p": r, "state": state, "today": l.get("flag") == "today"})
            o["design"] = o["design"] or l.get("flag") != "today"
        if r in ins:
            ins[r].append({"n": t, "from": w, "state": state, "rate": rate, "age": age, "today": l.get("flag") == "today"})
    # what a program sends that the design names no reader for
    for t, tv in topics.items():
        for p, s in (tv.get("senders") or {}).items():
            if p in outs and t not in outs[p] and not _private(t, private):
                outs[p][t] = {"n": t, "rate": s.get("rate"), "age": s.get("age"), "unseen": False, "to": [], "design": False,
                              "extra": True}
    calls = {n: [] for n in names}
    serves = {n: [] for n in names}
    for a in brain.get("asks") or []:
        unseen = _private(a["s"], private)
        state = "unseen" if unseen else a["state"]
        item = {"n": a["s"], "state": state, "calls": a.get("n") or 0, "age": a.get("age"),
                "flowing": a["state"] == "called" and a.get("age") is not None and a["age"] <= FLOW_MS,
                "today": a.get("flag") == "today", "extra": a.get("flag") == "extra"}
        if a.get("c") in calls:
            calls[a["c"]].append(dict(item, to=a.get("p")))
        if a.get("p") in serves:
            serves[a["p"]].append(dict(item, by=a.get("c")))

    out = []
    for n in names:
        ages = [s.get("age") for t, tv in topics.items() if not _private(t, private)
                for p, s in (tv.get("senders") or {}).items() if p == n and s.get("age") is not None]
        age = min(ages) if ages else None
        row = rows.get(n) or {}
        sends = sorted(outs[n].values(), key=lambda o: (not o["design"], -(o["rate"] or 0), o["n"]))
        out.append({"p": n, "role": _plain(design["programs"][n].get("role")), "status": _plain(design["programs"][n].get("status")),
                    "col": lay["col"][n], "row": lay["row"][n], "run": _run(row), "cpu": row.get("cpu"),
                    "age": age, "lit": age is not None and age <= LIT_MS,
                    "rate": round(sum(o["rate"] or 0 for o in sends), 2),
                    "out": sends, "in": sorted(ins[n], key=lambda i: (i["today"], i["n"], i["from"])),
                    "calls": calls[n], "serves": serves[n]})
    return {"programs": out, "cols": lay["cols"], "back": lay["back"], "lit_ms": LIT_MS, "flow_ms": FLOW_MS}
