"""turns.py: the Turns view's rows, made from what the lamp side already sends (the bus fields lamp_loop.py
reads whole for a fixed list, and journal_filter.py's cut journal lines). Ids, codes, numbers and times only:
nothing here can hold a word a person said or the lamp answered, because nothing that reaches it does.

One row per line the lamp heard (`hearing/line`), newest first:
  when          the line's first message
  wake          the highest `name/heard` score from 2 s before the line to its end (or pai-name's journal)
  call          why it was said to the lamp: `hearing/line`'s called.why (name, window, touch, computer), or
                "words" when the voice's verdict says the text shows it was called; "none" when it wasn't
  mind          the mind's decision for it: said, or quiet and why (`mind/decision`, else pai-mind's journal)
  first_ms      the first answer audio, ms after the words were heard (pai-voice's journal), else the mind's
                first words, ms after the line came to it (pai-mind's journal)
  acts          each act of that decision with its `robot/outcome`: done, failed, refused or cut
  cut           whether the answer was cut: pai-mind's line ended cut or superseded, or the voice's own act
                for it was cut

And one row per start of the lamp's own (an impulse on `skills/impulses` or `mood/impulses` that the choice
judged on `policy/decisions`): the impulse (its skill and kind), the choice's latest verdict (go, wait or
dropped, and why) and whether it ever went, and the act it led to with its outcome.

How rows are joined, and what can only be joined by time today, is in each row's `join`: "id" where the ids
carry over, "time" where they don't (pai-mind names a line by its own id while the voice hands it lines by its
chat door, not by `mind/hear` with `hearing/line`'s id).
"""
import collections

KEEP_LINES = 60          # lines kept (the view shows them all, newest first)
KEEP_OWN = 40            # own starts kept
OUTCOME_WORD = {"did": "done", "failed": "failed", "dropped": "refused", "cut": "cut"}
# The voice's verdict codes (journal_filter.PLAYED) that say how a line was called, where hearing/line didn't
CALLED_BY_VERDICT = {"hey_lamp": "name", "name_near": "name", "name_room": "name", "text_called": "words",
                     "within_20s": "window", "after_call": "window", "going_on": "window"}
CUT_ENDINGS = ("cut", "superseded")


class Turns:
    def __init__(self):
        self.lines = collections.OrderedDict()            # hearing/line id -> its facts
        self.names = collections.deque(maxlen=200)        # (lamp ms, score)
        self.decisions = collections.deque(maxlen=200)    # mind/decision fields
        self.outcomes = collections.deque(maxlen=400)     # robot/outcome fields
        self.mind_lines = collections.deque(maxlen=100)   # pai-mind's journal: a line's ending and times
        self.mind_decs = collections.deque(maxlen=100)    # pai-mind's journal: a decision's ids
        self.voice = collections.deque(maxlen=300)        # pai-voice's journal: heard, verdict, first
        self.own = collections.OrderedDict()              # impulse id -> its verdicts
        self.impulses = {}                                # impulse id -> {skill, kind, from}
        self.seen = collections.deque(maxlen=2000)        # keys of what was taken, so a re-read adds nothing
        self.seen_set = set()

    # -- what comes in ----------------------------------------------------------------------------------
    def _once(self, key):
        if key in self.seen_set:
            return False
        if len(self.seen) == self.seen.maxlen:
            self.seen_set.discard(self.seen[0])
        self.seen.append(key)
        self.seen_set.add(key)
        return True

    def field(self, topic, at, f, pid=None):
        """One message's whole-read fields (lamp_loop.FIELDS), as the listener sends them."""
        if not isinstance(f, dict) or not isinstance(at, int):
            return
        if topic == "hearing/line" and f.get("line"):
            ln = self.lines.get(f["line"])
            if ln is None:
                ln = self.lines[f["line"]] = {"id": f["line"], "first_at": at, "final_at": None, "called": None,
                                              "called_at": None}
                while len(self.lines) > KEEP_LINES:
                    self.lines.popitem(last=False)
            called = f.get("called") if isinstance(f.get("called"), dict) else {}
            if called.get("open") and not ln["called_at"]:
                ln["called_at"] = at
            if called or ln["called"] is None:
                ln["called"] = called
            if f.get("final") and not ln["final_at"]:
                ln["final_at"] = at
        elif topic == "name/heard" and isinstance(f.get("score"), (int, float)):
            if self._once(("name", at)):
                self.names.append((at, float(f["score"])))
        elif topic == "mind/decision" and f.get("id"):
            if self._once(("decision", f["id"])):
                self.decisions.append(dict(f, at=at))
        elif topic == "robot/outcome" and f.get("ask"):
            if self._once(("outcome", f["ask"], f.get("outcome"))):
                self.outcomes.append(dict(f, at=at))
        elif topic == "policy/decisions" and f.get("impulse") and f.get("verdict"):
            own = self.own.get(f["impulse"])
            if own is None:
                own = self.own[f["impulse"]] = {"id": f["impulse"], "first_at": at, "verdicts": []}
                while len(self.own) > KEEP_OWN:
                    self.own.popitem(last=False)
            v = {"at": at, "verdict": f["verdict"], "why": f.get("why"), "to": f.get("to"), "opening": f.get("opening")}
            if not own["verdicts"] or {k: own["verdicts"][-1].get(k) for k in ("verdict", "why", "to")} != \
                    {k: v.get(k) for k in ("verdict", "why", "to")}:
                own["verdicts"].append(v)
                del own["verdicts"][:-12]

    def journal(self, ev):
        """One journal event, cut on the lamp (journal_filter.reduce)."""
        k, at = ev.get("k"), ev.get("at")
        if not isinstance(at, int):
            return
        if k == "woke" and isinstance(ev.get("score"), (int, float)):
            if self._once(("name", at)):
                self.names.append((at, float(ev["score"])))
        elif k == "mline" and ev.get("line"):
            if self._once(("mline", ev["line"])):
                self.mind_lines.append(ev)
        elif k == "mdecision" and ev.get("id"):
            if self._once(("mdecision", ev["id"])):
                self.mind_decs.append(ev)
        elif k in ("heard", "verdict", "first"):
            if self._once((k, ev.get("request"), at)):
                self.voice.append(ev)

    def kept(self, status):
        """The kept impulses the lamp side read (status `impulses` and `mood_impulses`): each id's skill and kind."""
        for slot, source in (("impulses", "skills"), ("mood_impulses", "mood")):
            value = (status or {}).get(slot)
            for imp in (value or {}).get("impulses") or [] if isinstance(value, dict) else []:
                if isinstance(imp, dict) and imp.get("id") and imp["id"] not in self.impulses:
                    self.impulses[imp["id"]] = {"skill": imp.get("skill"), "kind": imp.get("kind"), "from": source}
        if len(self.impulses) > 400:
            keep = set(self.own)
            self.impulses = {k: v for k, v in self.impulses.items() if k in keep}

    # -- joins ------------------------------------------------------------------------------------------
    def _acts(self, cause):
        """The outcomes of a decision's or an impulse's acts: by `cause`, or an ask id under the cause's."""
        out = []
        for o in self.outcomes:
            if o.get("cause") == cause or str(o.get("ask", "")).startswith(cause + "-"):
                out.append({"who": o.get("who"), "what": o.get("what"), "outcome": OUTCOME_WORD.get(o.get("outcome"), o.get("outcome")),
                            "why": o.get("why"), "by": o.get("by"), "took_ms": o.get("took_ms"), "at": o["at"]})
        return out

    def _mind_line(self, start, end):
        """pai-mind's own line for a heard line, by time: it came to the mind between the line's start and 5 s
        after its end. The nearest to the end wins."""
        best = None
        for m in self.mind_lines:
            came = m["at"] - (m.get("end_ms") or 0)
            if start - 1000 <= came <= end + 5000:
                if best is None or abs(came - end) < abs(best[0] - end):
                    best = (came, m)
        return best

    def _decision_for(self, line_id, mind_line):
        for d in self.decisions:
            if d.get("cause") == "line" and d.get("cause_id") == line_id:
                return dict(d, join="id")
        if mind_line:
            mid = mind_line["line"]
            for d in self.decisions:
                if d.get("cause_id") == mid:
                    return dict(d, join="time")
            for d in self.mind_decs:
                if d.get("for") == mid:
                    return {"id": d["id"], "said": d.get("said"), "quiet": d.get("quiet"), "acts": None,
                            "at": d["at"], "join": "time", "from": "journal"}
        return None

    def _voice_for(self, start, end):
        heard = [v for v in self.voice if v.get("k") == "heard" and start - 2000 <= v["at"] <= end + 1500]
        if not heard:
            return None, None
        request = heard[-1].get("request")
        verdict = next((v for v in reversed(self.voice) if v.get("k") == "verdict" and v.get("request") == request), None)
        first = next((v for v in reversed(self.voice) if v.get("k") == "first" and v.get("request") == request), None)
        return verdict, first

    # -- what goes out ----------------------------------------------------------------------------------
    def row(self, ln):
        start = ln["first_at"]
        end = ln["final_at"] or start
        scores = [s for at, s in self.names if start - 2000 <= at <= (ln["final_at"] or start + 10000)]
        wake = round(max(scores), 3) if scores else None
        called = ln.get("called") or {}
        verdict, first = self._voice_for(start, end)
        if called.get("open"):
            call = called.get("why") or "open"
        elif verdict and verdict.get("played") and verdict.get("reason") in CALLED_BY_VERDICT:
            call = CALLED_BY_VERDICT[verdict["reason"]]
        else:
            call = "none" if ln["final_at"] else None
        ml = self._mind_line(start, end) if ln["final_at"] else None
        mind_line = ml[1] if ml else None
        d = self._decision_for(ln["id"], mind_line)
        mind = None
        acts = []
        if d:
            mind = {"id": d.get("id"), "said": bool(d.get("said")), "quiet": d.get("quiet"), "join": d.get("join")}
            acts = self._acts(d["id"]) if d.get("id") else []
            asked = d.get("acts")
            if isinstance(asked, list) and len(asked) > len(acts):
                mind["no_outcome"] = len(asked) - len(acts)
        elif verdict is not None and not verdict.get("played"):
            mind = {"held": verdict.get("reason") or "other"}     # the voice held it back: the mind never had it
        first_ms = None
        if first and isinstance(first.get("ms"), int):
            first_ms = {"ms": first["ms"], "from": "voice", "fixed": bool(first.get("fixed"))}
        elif mind_line and mind_line.get("first_ms") is not None:
            first_ms = {"ms": mind_line["first_ms"], "from": "mind"}
        cut = None
        if mind_line:
            cut = mind_line.get("ended") in CUT_ENDINGS
        voice_cut = [a for a in acts if a["who"] == "voice" and a["outcome"] == "cut"]
        if voice_cut:
            cut = True
        return {"line": ln["id"], "at": start, "final": bool(ln["final_at"]),
                "took_ms": (ln["final_at"] - start) if ln["final_at"] else None,
                "wake": wake, "call": call, "verdict": (verdict or {}).get("reason"), "mind": mind,
                "first": first_ms, "acts": acts, "cut": cut,
                # who cut the answer (the voice's outcome says), else "superseded" when a newer line did
                "cut_why": (voice_cut[0].get("by") if voice_cut and voice_cut[0].get("by") else None)
                or ("superseded" if (mind_line or {}).get("ended") == "superseded" else None),
                "join": "id" if (mind or {}).get("join") == "id" else ("time" if mind_line else None)}

    def own_row(self, own):
        imp = self.impulses.get(own["id"]) or {}
        last = own["verdicts"][-1]
        went = next((v for v in own["verdicts"] if v["verdict"] == "go"), None)
        acts = self._acts(own["id"])
        moment = next((d for d in self.decisions if d.get("cause") == "moment" and d.get("cause_id") == own["id"]), None)
        if moment:
            acts += self._acts(moment["id"])
        return {"impulse": own["id"], "at": own["first_at"], "skill": imp.get("skill"), "kind": imp.get("kind"),
                "from": imp.get("from"), "verdict": last["verdict"], "why": last.get("why"), "to": last.get("to"),
                "went_at": went["at"] if went else None, "verdicts": len(own["verdicts"]),
                "mind": {"id": moment["id"], "said": bool(moment.get("said")), "quiet": moment.get("quiet")} if moment else None,
                "acts": acts}

    def snapshot(self, t=None):
        rows = [self.row(ln) for ln in self.lines.values()]
        rows.sort(key=lambda r: r["at"], reverse=True)
        own = [self.own_row(o) for o in self.own.values()]
        own.sort(key=lambda r: r["at"], reverse=True)
        return {"lines": rows, "own": own, "t": t}
