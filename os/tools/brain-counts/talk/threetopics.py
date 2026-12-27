"""Three topics followed to whoever needs them, for each line somebody says: memory/people/<id>, tasks/request, memory/today.
usage (from the folder of the runs): python3 -B -I threetopics.py RUN… [--each]
A run is a folder with bus.jsonl or bus.jsonl.gz, a line {"t": topic, "at": unix ms, "by": …, "b": body}. Counts and ids only, never a word:
--each names each miss by its run, its line's or ask's id and what is missing.

What stands where (contracts 0.150, 0.239, 0.245, 0.424): what a person said and the answer go to THEIR page, `last` on memory/people/<id>.
memory/today has the thinking's notes and what the room asked for, and never an exchange. So "does what was just said stand there?" is asked of the
page it belongs on. What a model was given is on no topic: "the next answer can have it" means that it was told before that answer began.
Somebody else's page: three words of it in a row that nothing else had given the lamp. A fact told in other words isn't seen, and a line whose
speaker nobody knows has no page: both are said, neither is counted as right for the first bar."""
import collections, gzip, json, os, re, sys

SOON_MS = 1000                    # the PM's bar: within a second
SHOWN = 300                       # TASK_WORK_MOST_CHARS: tasks/progress cuts a longer goal there, with an ellipsis
WISHES = ("from_now_on", "remind_when", "not_any_more")
WANTED = {"hearing/line", "call/verdict", "voice/line", "mind/decision", "act/progress", "tasks/request", "tasks/progress", "memory/today", "memory/week",
          "thought/step", "world/state", "memory/forgot", "memory/forgot_one"}
TOPIC = re.compile(r'^\{"t": ?"([^"]+)"')
norm = lambda text: " ".join(re.findall(r"\w+", re.sub(r"\[[^\]]*\]", " ", text or "").lower().replace("’", "").replace("'", "")))


def rows(run):
    path = os.path.join(run, "bus.jsonl")
    with (open(path, errors="replace") if os.path.exists(path) else gzip.open(path + ".gz", "rt", errors="replace")) as lines:
        for line in lines:
            found = TOPIC.match(line)
            if found and (found[1] in WANTED or found[1].startswith("memory/people/")):
                try:
                    row = json.loads(line)
                    yield row["at"], row["t"], row["b"]
                except (ValueError, KeyError):
                    continue


def threes(text):
    words = norm(text).split()
    return {tuple(words[n:n + 3]) for n in range(len(words) - 2)}


def page_texts(page):
    """What is known of a person, without the lamp's own sentences to them, which are much the same to everybody."""
    week = (page.get("week") or {}).get("text") or ""
    return [page.get("about") or "", week, *(a.get("text") or "" for a in page.get("asked") or []), *(e.get("heard") or "" for e in page.get("last") or [])]


class Run:
    def __init__(self, name, found):
        self.name, self.pages, self.today, self.week = name, collections.defaultdict(list), [], []
        self.lines, self.verdicts, self.replies, self.decided = {}, {}, collections.defaultdict(list), {}
        self.asks, self.works, self.ended, self.notes, self.seen, self.wishes, self.forgets = {}, {}, {}, [], [], {}, []
        self.withheld, self.heard = set(), []
        for at, topic, b in sorted(found, key=lambda row: row[0]):
            if topic.startswith("memory/people/"):
                self.pages[topic.split("/")[2].replace("_", "-")].append((at, b))
            elif topic == "memory/today":
                self.today.append((at, b))
            elif topic == "memory/week":
                self.week.append((at, b))
            elif topic.startswith("memory/forgot"):
                self.forgets.append(at)
            elif topic == "hearing/line" and b.get("final"):
                first = self.lines.setdefault(b["line"], {"at": at, "words": [], "face": None, "care": False})
                first["words"] += [b["words"]] if b.get("words") else []
                first["face"] = first["face"] or b.get("face")
                first["care"] |= bool(b.get("care") or b.get("harm"))
            elif topic == "call/verdict" and b.get("settled") and b.get("line"):
                self.verdicts[b["line"]] = b
            elif topic == "voice/line":
                self.heard.append((at, b.get("text") or ""))
                if b.get("answers") and b.get("source") == "reply":
                    self.replies[b["answers"]].append((at, b))
            elif topic == "mind/decision" and b.get("cause") == "line":
                self.decided.setdefault(b["cause_id"], at)
                if b.get("withheld"):
                    self.withheld.add(b["cause_id"])
                for act in b.get("acts") or []:
                    # A refused act carries its code in `setting`.
                    if act.get("actor") == "memory" and act.get("verb") in WISHES and not act.get("setting"):
                        self.wishes.setdefault((b["cause_id"], act["verb"]), at)
            elif topic == "tasks/request":
                self.asks.setdefault(b["id"], (at, b))
            elif topic == "tasks/progress":
                for work in b.get("tasks") or []:
                    if work.get("ask"):
                        self.works.setdefault(work["ask"], (at, work))
            elif topic == "act/progress" and b.get("status") in ("done", "stopped") and b.get("id"):
                self.ended.setdefault(b["id"], b)
            elif topic == "thought/step":
                self.notes += [(at, b.get("id"), a["what"]) for a in b.get("actions") or [] if a.get("kind") == "note" and a.get("what")]
            elif topic == "world/state":
                here = {face: p["person"] for p in b.get("people") or [] if p.get("person")
                        for face in [p.get("track"), *(p.get("ids") or []), *((p.get("face") or {}).get("ids") or [])] if face}
                if here and (not self.seen or self.seen[-1][1] != here):
                    self.seen.append((at, here))
                elif not here and self.seen and self.seen[-1][1]:
                    self.seen.append((at, {}))

    def speaker(self, line, until=None):
        """Memory's id of whose face said it, as the world had it when the line was over (or by `until`); none when nobody can tell. Somebody can
        become known by the very line they say."""
        said = self.lines.get(line)
        if not said or not said["face"]:
            return None
        until = until or said["at"]
        for at, here in reversed(self.seen):
            if at <= until and said["face"] in here:
                return here[said["face"]]
        return None

    def begun(self, line):
        """When its answer began to be made or said: whatever came first."""
        return min([self.decided[line]] if line in self.decided else [at for at, _ in self.replies[line]], default=None)

    def forgot_between(self, since, until):
        return any(since <= at <= until for at in self.forgets)


def newest(told, at):
    before = [page for when, page in told if when <= at]
    return before[-1] if before else None


def people(run, tell):
    """Whose page was it, was it there before the answer, and did the answer use nobody else's."""
    for line in run.replies:
        if line not in run.lines:
            continue
        who, begun = run.speaker(line), run.begun(line)
        tell("answers", line)
        if who is None:
            tell("nobody known said it", line)
        else:
            page = newest(run.pages.get(who, []), begun)
            later = next((p for at, p in run.pages.get(who, []) if at > begun), None)
            if page is None and later is not None and len(later.get("last") or []) <= 1 and not any(page_texts({**later, "last": []})):
                tell("their first line, nothing was known yet", line)
                who = "new"
            elif page is None and later is None:
                tell("no page of theirs on the whole recording", line, bad="page")
            elif page is None:
                tell("their page came only after the answer", line, bad="page")
            else:
                tell("their page was there", line)
        # Three words in a row of somebody else's page that nothing else could have given it.
        known = set().union(*map(threes, [w for l in run.lines.values() if l["at"] <= begun + 1 for w in l["words"]]), *(threes(t) for at, t in run.heard if at < begun))
        for told in (run.today, run.week, run.pages.get(who, []) if who else []):
            page = newest(told, begun) or {}
            known |= set().union(*map(threes, page_texts(page) + [page.get("text") or ""] + [d.get("text") or "" for d in page.get("days") or []]))
        answer = set().union(*(threes(b.get("text")) for _, b in run.replies[line])) - known
        others = [id for id, told in run.pages.items() if id != who and (page := newest(told, begun)) and answer & set().union(*map(threes, page_texts(page)))]
        tell("words of somebody else's page in it, please look" if others else "nothing of anybody else's page in it", line, bad="others" if others else None)


FIELDS = ("cause", "line_us", "person", "skill", "then", "for_person")


def jobs(run, tell):
    """Does the ask carry what it should, and has the job at the other end the same."""
    for ask, (at, b) in run.asks.items():
        line = b.get("cause")
        tell("asks", ask)
        tell("by a person's line" if line else "the lamp's own", ask)
        wrong = []
        if not (b.get("words") or "").strip():
            wrong.append("no words")
        if line:
            if line not in run.lines:
                tell("its line isn't on the recording", ask)
            else:
                who = run.speaker(line)
                if b.get("person") not in (who, run.speaker(line, at)):
                    wrong.append("nobody named as asking, though known" if not b.get("person") else "a person named whom nobody saw saying it" if not who else "another person than who said it")
                ended = run.verdicts.get(line, {}).get("ended_us")
                if b.get("line_us") is None:
                    wrong.append("no time of the line")
                elif ended is not None and b["line_us"] != ended:
                    wrong.append("another time than the line's")
            # The talk words the job, and the line itself stays at home on purpose: it may hold something private beside the request, and nobody
            # marks such a line (PM, 27 Dec). So a job in other words is counted and no miss. A `said` that is there must be the line's.
            theirs = [norm(w) for w in run.lines.get(line, {"words": []})["words"]]
            if theirs and b.get("said") and norm(b["said"]) not in theirs:
                wrong.append("words given as the line's that aren't")
            elif theirs and not b.get("said") and not any(norm(b.get("words")) in w for w in theirs):
                tell("put in other words by the talk", ask)
            for field in ("before", "wishes", "then"):
                if b.get(field):
                    tell(f"with `{field}`", ask)
        elif not b.get("because"):
            wrong.append("not why the lamp chose it")
        for what in wrong:
            tell("ask: " + what, ask, bad="ask")
        if not wrong:
            tell("ask: whole", ask)
        if ask not in run.works:
            end = run.ended.get(ask)
            if end:
                tell("refused, and said why" if end.get("why") else "refused without a why", ask, bad=None if end.get("why") else "job")
            else:
                tell("job: never told at the other end", ask, bad="job")
            continue
        job = run.works[ask][1]
        words = (b.get("words") or "").strip()
        goal = words if len(words) <= SHOWN else words[:SHOWN - 1] + "…"
        differs = [field for field in FIELDS if job.get(field) != b.get(field)] + (["tell"] if bool(job.get("tell")) != bool(b.get("tell")) else [])
        differs += ["words"] if (job.get("goal") or "") != goal and not run.forgot_between(at, run.works[ask][0]) else []
        differs += ["on"] if b.get("on") and job.get("on") != b["on"] else []
        for field in differs:
            tell(f"job: another `{field}`", ask, bad="job")
        if not differs:
            tell("job: the same at the other end", ask)


def stands(told, since, has):
    """When it stood there first: 0 when it did already."""
    now = newest(told, since)
    if now is not None and has(now):
        return 0
    return next((at - since for at, page in told if at > since and has(page)), None)


def today(run, tell):
    """Does what was just said, wished or noted stand on the page it belongs on within a second, and does the next answer have it."""
    begins = sorted((run.begun(line), line) for line in run.replies if line in run.lines)

    def judge(what, id, told, since, has, whose=None):
        took = stands(told, since, has)
        until = since + (took if took is not None else 60_000)
        if took is None and run.forgot_between(since, until):
            return tell(what + ": forgotten since", id)
        tell(what, id)
        ok = took is not None and took <= SOON_MS
        tell(f"{what}: " + ("stands there within a second" if ok else "stands there later" if took is not None else "never stands there"), id, bad=None if ok else "page")
        if took is not None:
            tell.times[what].append(took)
        after = next((at for at, line in begins if at > since and line != id and (whose is None or run.speaker(line) == whose)), None)
        if after is not None:
            tell(f"{what}: " + ("there before the next answer" if took is not None and since + took <= after else "not there as the next answer began"), id,
                 bad=None if took is not None and since + took <= after else "next")

    for line, said in run.replies.items():
        heard = run.lines.get(line)
        who = run.speaker(line)
        if not heard or who is None:
            continue
        if heard["care"] or line in run.withheld:
            tell("exchange kept off the page on purpose", line)
            continue
        words = [norm(w) for w in heard["words"]]

        def has(page):
            kept = [norm((e.get("heard") or "").rstrip("….")) for e in page.get("last") or []]
            return any(k and (k == w or w.startswith(k) and len(k.encode()) > 200) for k in kept for w in words)
        # It is told after its answer: with the last of the answer's lines.
        judge("exchange on their page", line, run.pages.get(who, []), max(at for at, _ in said), has, who)
    for (line, verb), at in run.wishes.items():
        who = run.speaker(line)
        told = run.pages.get(who, []) if who else run.today
        before = [(a.get("id"), a.get("text")) for a in (newest(told, run.lines.get(line, {"at": at})["at"]) or {}).get("asked") or []]
        judge("wish on " + ("their page" if who else "today's page"), line, told, at, lambda page: [(a.get("id"), a.get("text")) for a in page.get("asked") or []] != before, who)
    for at, id, what in run.notes:
        note = norm(what)[:60].strip()
        if note:
            judge("note of the thinking on today's page", id, run.today, at, lambda page: note in norm(page.get("text")))


BARS = {"memory/people: whose page, and there": ("their page was there", "page"),
        "memory/people: nothing of somebody else's": ("nothing of anybody else's page in it", "others"),
        "tasks/request: whole as asked": ("ask: whole", "ask"),
        "tasks/request: the same at the other end": ("job: the same at the other end", "job"),
        "what was just said: on its page within a second": ("stands there within a second", "page"),
        "what was just said: there before the next answer": ("there before the next answer", "next")}


def follow(run):
    """Each part's counts, its misses by kind, and how long things took."""
    out = {}
    for part in (people, jobs, today):
        counts, bad = collections.Counter(), []

        def tell(what, id, bad=None, misses=bad):
            counts[what] += 1
            if bad:
                misses.append((bad, id, what))
        tell.times = collections.defaultdict(list)
        part(run, tell)
        out[part.__name__] = (counts, bad, tell.times)
    return out


def bar(name, counts, bad):
    good, kind = BARS[name]
    right = sum(n for what, n in counts.items() if what == good or what.endswith(": " + good))
    wrong = len({id for k, id, _ in bad if k == kind}) if kind in ("ask", "job") else sum(k == kind for k, _, _ in bad)
    return right, right + wrong


def main(argv):
    each, names = "--each" in argv, [a for a in argv if not a.startswith("-")]
    total = {part: (collections.Counter(), [], collections.defaultdict(list)) for part in ("people", "jobs", "today")}
    for name in names:
        found = follow(Run(name, rows(name)))
        for part, (counts, bad, times) in found.items():
            total[part][0].update(counts)
            total[part][1].extend((kind, f"{name} {id}", what) for kind, id, what in bad)
            for what, took in times.items():
                total[part][2][what].extend(took)
    for part, topic in (("people", "memory/people/<id>"), ("jobs", "tasks/request"), ("today", "what was just said (memory/people, memory/today)")):
        counts, bad, times = total[part]
        print(f"== {topic}")
        for what, n in sorted(counts.items(), key=lambda item: (item[0].split(":")[0], -item[1])):
            print(f"   {n:5}  {what}")
        for what, took in sorted(times.items()):
            took.sort()
            print(f"          {what}: {took[len(took) // 2]} ms in the middle, {took[-1]} ms at most")
        if each:
            for _, id, what in bad:
                print(f"     MISS {id}: {what}")
    print("== bars, 98 of 100 for a nine")
    for name in BARS:
        counts, bad, _ = total["people" if name.startswith("memory") else "jobs" if name.startswith("tasks") else "today"]
        right, all_of = bar(name, counts, bad)
        print(f"   {name}: {right} of {all_of}" + (f" ({100 * right / all_of:.0f} in 100){'' if right >= 0.98 * all_of else ', below'}" if all_of else ", nothing to judge"))


if __name__ == "__main__":
    main(sys.argv[1:])
