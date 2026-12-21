# boxes.py: the Brain view. Brain v3's own diagram (os/docs/brain-v3.md, "How the parts work together"),
# its boxes and arrows, made live from what the dashboard already collects.
#
# The drawing is read from the design, never typed in here: each box and each arrow, its words, and whether
# it is a topic (solid) or a service (dashed). A box holds the programs its own words name. The design's
# words name no program for a few boxes (the devices, the detectors, what runs on the lamp at once), so
# PLACED says which of the design's programs are drawn there, and SPLIT which of a program's topics belong to
# another of its boxes (the voice hears and speaks; the body moves and feels its joints). dash-test.py fails
# when the design gains a program that no box holds, or a box this file names is gone.
#
# What is live comes from collect.py's Brain snapshot: each link of the design (topic, sender, reader) with
# its state and its sender's rate, each ask with its state and its calls, and each topic's senders with
# their rate and when last seen. Names, states, rates and times only: nothing here reads a message.
import re

# The design's programs that its diagram's words do not name, by the box they are drawn in.
PLACED = {
    "S": ["pai-name", "pai-call", "pai-posture", "pai-eyes", "pai-ears", "pai-controls", "pai-air"],
    "A": ["pai-attention", "pai-mood", "pai-expression", "pai-gate"],
    "C": ["pai-policy"],
}
# (program, the topics or asks of it that belong to another box, that box): the first match wins.
SPLIT = [
    ("pai-voice", r"^mic2/", "D"),
    ("pai-body", r"^body/(joint_states|limits)$", "D"),
    ("pai-voice", r"^(hearing/|name/|mind/(hear|words)$)", "S"),
    ("pai-body", r"^body/hand$", "S"),
    ("pai-skills", r"^skills/impulses$", "A"),
]
LIT_MS = 2000            # a box or a program lights when it has published within this
FLOW_MS = 60_000         # an ask counts as flowing when called within this

DIAGRAM_START = "## 2. How the parts work together"
PROGRAM = re.compile(r"\bpai-[a-z0-9-]+")
# The diagram is a mermaid flowchart. What this reads of it: a box, `ID`, with its words in any of mermaid's
# shapes (`ID["words"]`, `ID(words)`, `ID{words}`, ...), quoted or not, with or without `:::class`; an arrow,
# solid (`-->`, `---`, thick `==>`) or dashed (`-.->`, `-.-`), with its words as `|words|`, inside the arrow
# (`-- words -->`, `-. words .->`, `== words ==>`) or none; chains (`A --> B --> C`) and `&` (`A & B --> C`);
# and subgraphs, whose boxes are drawn as boxes (the subgraph is kept as each box's group). Styling lines are
# passed over. Any other line is an error, so a drawing this cannot read fails dash-test.py, never the page.
_SHAPES = [("[[", "]]"), ("[(", ")]"), ("([", "])"), ("((", "))"), ("{{", "}}"), ("[/", "/]"), ("[\\", "\\]"),
           ("[", "]"), ("(", ")"), ("{", "}"), (">", "]")]
# an id may hold a dash, but never the start of an arrow (`A-->B`, `A-.->B`, `A---B`, `A==>B`)
_NODE_ID = re.compile(r"\s*([A-Za-z_](?:[\w]|-(?![-.>])(?<!=))*)")
_LINK = re.compile(r"""\s*(?:
      (?P<plain>-{2,}>|-{3,}|={2,}>|={3,}|-\.+->|-\.+-)(?:\s*\|(?P<pw>[^|]*)\|)?
    | --\s+(?P<sw>[^>]*?)\s*(?P<sa>-->|---)
    | -\.\s+(?P<dw>.*?)\s*(?P<da>\.->|\.-)
    | ==\s+(?P<tw>.*?)\s*(?P<ta>==>|===)
    )\s*""", re.X)
# styling and layout lines, each a whole word: a box called `graphs` or `directions` is still a box
_SKIP = re.compile(r"(?:flowchart|graph|direction|classDef|class|style|linkStyle|click)(?:\s|$)|%%")


def _label(raw):
    raw = raw.strip()
    if len(raw) >= 2 and raw[0] == raw[-1] == '"':
        raw = raw[1:-1]
    return re.sub(r"\s*<br\s*/?>\s*", " ", raw).strip()


def _node(line, at):
    """One box at `at`: (id, its words or None, where it ends), or None."""
    m = _NODE_ID.match(line, at)
    if not m:
        return None
    nid, at = m.group(1), m.end()
    words = None
    for o, c in _SHAPES:
        if line.startswith(o, at):
            end = line.find('"' + c, at) + 1 if line.startswith('"', at + len(o)) else line.find(c, at + len(o))
            if end <= 0:
                return None
            words, at = _label(line[at + len(o):end]), end + len(c)
            break
    m = re.match(r":::[\w-]+", line[at:])
    if m:
        at += m.end()
    return nid, words, at


def _group(line, at):
    """`A & B & C` at `at`: ([(id, words)...], where it ends), or None."""
    out = []
    while True:
        n = _node(line, at)
        if n is None:
            return None
        out.append(n[:2])
        m = re.match(r"\s*&\s*", line[n[2]:])
        if not m:
            return out, n[2]
        at = n[2] + m.end()


def parse(text):
    """The diagram's boxes and arrows from the design doc's text: {"boxes": [...], "edges": [...]}."""
    at = text.find(DIAGRAM_START)
    if at < 0:
        raise ValueError("no section %r in the design" % DIAGRAM_START)
    m = re.search(r"```mermaid\n(.*?)```", text[at:], re.S)
    if not m:
        raise ValueError("no diagram in the design's section 2")
    boxes, edges, groups = {}, [], []

    def name(nid, words):
        if words is not None:
            if boxes.get(nid) and boxes[nid]["label"] != words:
                raise ValueError("box %s has two labels" % nid)
            title, _, detail = words.partition(":")
            boxes[nid] = {"id": nid, "label": words, "title": title.strip(), "detail": detail.strip(),
                          "named": sorted(set(PROGRAM.findall(words)), key=words.find),
                          "group": groups[-1] if groups else None}
        else:
            boxes.setdefault(nid, None)

    for line in m.group(1).splitlines():
        line = line.strip().rstrip(";").strip()
        if not line or _SKIP.match(line):
            continue
        if line == "end":
            if not groups:
                raise ValueError("an `end` with no subgraph open")
            groups.pop()
            continue
        if line.startswith("subgraph "):
            g = _node(line, len("subgraph "))
            if g is None:
                raise ValueError("a line of the diagram not read: %s" % line[:80])
            groups.append(g[1] or g[0])
            continue
        first = _group(line, 0)
        if first is None:
            raise ValueError("a line of the diagram not read: %s" % line[:80])
        left, at = first
        for nid, words in left:
            name(nid, words)
        while at < len(line):
            k = _LINK.match(line, at)
            nxt = _group(line, k.end()) if k else None
            if not k or nxt is None:
                raise ValueError("a line of the diagram not read: %s" % line[:80])
            arrow = k.group("plain") or k.group("sa") or k.group("da") or k.group("ta")
            words = next((w for w in (k.group("pw"), k.group("sw"), k.group("dw"), k.group("tw")) if w is not None), "")
            right, at = nxt
            for nid, w in right:
                name(nid, w)
            for a, _ in left:
                for b, _ in right:
                    edges.append({"from": a, "to": b, "words": _label(words), "dashed": "." in arrow})
            left = right
    if groups:
        raise ValueError("a subgraph with no `end`: %s" % groups[-1])
    unnamed = [k for k, v in boxes.items() if v is None]
    if unnamed:
        raise ValueError("boxes with no words: %s" % ", ".join(unnamed))
    return {"boxes": [boxes[k] for k in boxes], "edges": edges}


def ranks(diagram):
    """Each box's column, left to right: the longest path to it, with the arrows that go back (a cycle's
    last step, found in the diagram's own order) left out."""
    ids = [b["id"] for b in diagram["boxes"]]
    out = {i: [e["to"] for e in diagram["edges"] if e["from"] == i] for i in ids}
    back, state = set(), {}

    def visit(n):
        state[n] = 1
        for m in out[n]:
            if state.get(m) == 1:
                back.add((n, m))
            elif m not in state:
                visit(m)
        state[n] = 2

    for i in ids:
        if i not in state:
            visit(i)
    rank = {i: 0 for i in ids}
    for _ in ids:
        for e in diagram["edges"]:
            if (e["from"], e["to"]) not in back:
                rank[e["to"]] = max(rank[e["to"]], rank[e["from"]] + 1)
    return rank, back


def drawing(design_text, programs, placed=None, split=None):
    """The diagram with each box's programs, columns and rows, and the arrows that go back. `programs` is
    the design's table of programs (brain_design's), so a program the design gains is placed or reported.
    `placed` and `split` are PLACED and SPLIT unless a test gives its own."""
    placed = PLACED if placed is None else placed
    split = SPLIT if split is None else split
    d = parse(design_text)
    rank, back = ranks(d)
    ids = {b["id"] for b in d["boxes"]}
    gone = sorted(set(placed) - ids) + sorted({box for _, _, box in split} - ids)
    if gone:
        raise ValueError("boxes this view places programs in are not in the diagram: %s" % ", ".join(gone))
    home = {}
    for b in d["boxes"]:
        for p in b["named"]:
            home.setdefault(p, b["id"])
    for box, ps in placed.items():
        for p in ps:
            home.setdefault(p, box)
    rows = {}
    for b in d["boxes"]:
        r = rank[b["id"]]
        b["col"], b["row"] = r, rows.get(r, 0)
        rows[r] = b["row"] + 1
        b["programs"] = [p for p in programs if home.get(p) == b["id"]] + \
                        [p for p in b["named"] if p not in programs and home.get(p) == b["id"]]
        b["also"] = sorted({p for p, _, box in split if box == b["id"] and home.get(p) != b["id"]})
    for e in d["edges"]:
        e["back"] = (e["from"], e["to"]) in back
    return {"boxes": d["boxes"], "edges": d["edges"], "home": home, "split": split,
            "unplaced": sorted(p for p in programs if p not in home)}


def box_of(draw, program, name):
    """The box a program's topic or ask belongs to."""
    for p, pattern, box in draw["split"]:
        if p == program and re.search(pattern, name):
            return box
    return draw["home"].get(program)


def _private(name, private):
    return any(name == p or (p.endswith("/") and name.startswith(p)) for p in private)


def live(draw, brain, private=()):
    """The drawing made live from collect.py's Brain snapshot. `private`: the topics, or families ending in
    "/", the listener never listens to (they stay on the lamp, or carry sound): shown, never judged."""
    if not draw or not brain or brain.get("error"):
        return None
    topics = brain.get("topics") or {}
    progs = brain.get("programs") or {}
    titles = {b["id"]: b["title"] for b in draw["boxes"]}

    # every item of the design: a topic link or an ask, with the boxes at both ends
    items = []
    for l in brain.get("links") or []:
        unseen = _private(l["t"], private)
        # "today": how today's code does it, which the design replaces: shown, never judged
        today = l.get("flag") == "today"
        items.append({"n": l["t"], "kind": "topic", "w": l["w"], "r": l["r"], "today": today,
                      "fb": box_of(draw, l["w"], l["t"]), "tb": box_of(draw, l["r"], l["t"]),
                      "state": "unseen" if unseen else ("awaited" if l["state"] == "awaited" else l["state"]),
                      "ok": None if unseen or today or l["state"] == "awaited" else l["state"] == "flowing",
                      "rate": None if unseen else l.get("rate"), "age": None if unseen else l.get("age")})
    for a in brain.get("asks") or []:
        if a.get("flag") == "extra" or not a.get("p"):
            continue
        unseen = _private(a["s"], private)
        today = a.get("flag") == "today"
        flowing = a["state"] == "called" and a.get("age") is not None and a["age"] <= FLOW_MS
        ready = a["state"] in ("called", "idle", "socket")
        items.append({"n": a["s"], "kind": "ask", "w": a["c"], "r": a["p"], "today": today,
                      "fb": box_of(draw, a["c"], a["s"]), "tb": box_of(draw, a["p"], a["s"]),
                      "state": "unseen" if unseen else ("awaited" if a["state"] == "awaited" else a["state"]),
                      "ok": None if unseen or today or a["state"] == "awaited" else ready,
                      "flowing": flowing, "calls": a.get("n"), "rate": None, "age": None if unseen else a.get("age")})

    # the arrows: their items, by name, and a colour from the names that can be judged
    edges = []
    drawn = set()
    for e in draw["edges"]:
        mine = [x for x in items if x["fb"] == e["from"] and x["tb"] == e["to"]]
        drawn.update(id(x) for x in mine)
        by = {}
        for x in mine:
            by.setdefault((x["kind"], x["n"]), []).append(x)
        names, rate, seen = [], 0.0, {}
        for (kind, n), xs in sorted(by.items(), key=lambda kv: kv[0][1]):
            judged = [x for x in xs if x["ok"] is not None]
            ok = None if not judged else any(x["ok"] for x in judged)
            for x in xs:
                if x["kind"] == "topic" and x["rate"] and (n, x["w"]) not in seen:
                    seen[(n, x["w"])] = x["rate"]
            ages = [x["age"] for x in xs if x["age"] is not None]
            names.append({"n": n, "kind": kind, "ok": ok, "today": all(x["today"] for x in xs),
                          "state": "flowing" if any(x["state"] in ("flowing",) or x.get("flowing") for x in xs)
                          else (xs[0]["state"] if len({x["state"] for x in xs}) == 1 else "mixed"),
                          "from": sorted({x["w"] for x in xs}), "to": sorted({x["r"] for x in xs}),
                          "rate": (round(sum(x["rate"] for x in xs if x["rate"]), 2)
                                   if kind == "topic" and any(x["rate"] for x in xs) else None),
                          "calls": sum(x.get("calls") or 0 for x in xs) if kind == "ask" else None,
                          "age": min(ages) if ages else None})
        rate = round(sum(seen.values()), 2)
        judged = [x for x in names if x["ok"] is not None]
        good = sum(1 for x in judged if x["ok"])
        colour = ("none" if not judged else "green" if good == len(judged) else "amber" if good else "red")
        edges.append({"from": e["from"], "to": e["to"], "words": e["words"], "dashed": e["dashed"], "back": e["back"],
                      "colour": colour, "rate": rate, "good": good, "judged": len(judged), "names": names})

    # the boxes: lit when one of their programs sent, within LIT_MS, a topic that belongs to the box
    boxes = []
    for b in draw["boxes"]:
        members = list(dict.fromkeys(b["programs"] + b["also"]))
        chips = []
        for p in members:
            last = None
            for t, f in topics.items():
                s = (f.get("senders") or {}).get(p)
                if s and s.get("age") is not None and box_of(draw, p, t) == b["id"]:
                    last = s["age"] if last is None else min(last, s["age"])
            row = progs.get(p) or {}
            run = ("running" if row.get("a") == "active" and row.get("s") in ("running", "listening")
                   else "not running" if row.get("unit") else "not on this lamp")
            chips.append({"p": p, "lit": last is not None and last <= LIT_MS, "age": last, "run": run,
                          "part": p in b["also"]})
        ins = _merged([_io(x, x["fb"], titles) for x in items if x["tb"] == b["id"] and x["fb"] != b["id"]], "from")
        outs = _merged([_io(x, x["tb"], titles) for x in items if x["fb"] == b["id"] and x["tb"] != b["id"]], "to")
        boxes.append({"id": b["id"], "title": b["title"], "detail": b["detail"], "col": b["col"], "row": b["row"],
                      "lit": any(c["lit"] for c in chips), "chips": chips,
                      "in": sorted(ins, key=lambda x: (x["n"], x["from"])), "out": sorted(outs, key=lambda x: (x["n"], x["to"]))})
    undrawn = sum(1 for x in items if id(x) not in drawn and x["fb"] != x["tb"])
    return {"boxes": boxes, "edges": edges, "undrawn": undrawn, "lit_ms": LIT_MS, "flow_ms": FLOW_MS}


def _io(x, other, titles):
    return {"n": x["n"], "kind": x["kind"], "from": x["w"], "to": x["r"], "box": titles.get(other) or "—", "today": x["today"],
            "state": x["state"], "rate": x["rate"], "calls": x.get("calls"), "age": x["age"]}


def _merged(rows, by):
    """One row per topic or ask and program at the other end: several readers in this box are one line."""
    out = {}
    for r in rows:
        k = (r["kind"], r["n"], r[by], r["box"])
        m = out.get(k)
        if m is None:
            out[k] = dict(r)
            continue
        if m["state"] != r["state"]:
            m["state"] = "flowing" if "flowing" in (m["state"], r["state"]) and r["kind"] == "topic" else "mixed"
        m["rate"] = max(m["rate"] or 0, r["rate"] or 0) or None
        m["age"] = r["age"] if m["age"] is None else m["age"] if r["age"] is None else min(m["age"], r["age"])
        if r.get("calls"):
            m["calls"] = (m.get("calls") or 0) + r["calls"]
    return list(out.values())
