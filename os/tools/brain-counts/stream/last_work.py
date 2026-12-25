"""last_work.py (core-loop-m2, 26 Dec, written at 04:36, before any run; Reviewer 4, 8076759650, on Learn's 83e1641e6d): "Last work ended 40 s ago, your act: task be a storm (did, your ask, act-it-out)." in every step after a skill or a job, for as long as the history has it. Does the thinking ask for the same again less often, or does it begin to talk about it?
Four ends (its own storm, its own dance, a person's job, its own that failed), 6, 40 and 180 s before, somebody at their work, nothing else new. Its own ask, the end and its answer to it stand in the history, as on the lamp.
Sides: without, with.   again = the same asked for once more   work = any skill or task   talks = it speaks; about = of the work that ended
RUNS (4), OPDIR, PERSON, OUT. One ask at a time. Invented."""
import base64, collections, json, os, random, re
import asked_beside as A
ENDS = {"storm": ("task: be a storm", "task be a storm (did, your ask, act-it-out)", r"storm|thunder"), "dance": ("skill: dance", "dance (did, your ask)", r"danc"),
        "theirs": (None, "job (did, look-for-things)", r"look.for|job|done|finished|found|find"), "failed": ("task: be a storm", "task be a storm (failed, your ask, act-it-out)", r"storm|thunder")}
AGE = {6: ("16:09", "6 s"), 40: ("16:09", "40 s"), 180: ("16:07", "3 min")}
def messages(side, end, age, picture):
    asked, words, _ = ENDS[end]; at, ago = AGE[age]; quiet = A.QUIET.format("nothing"); out = [{"role": "system", "content": A.opening("none", 0)}]
    out += [{"role": "user", "content": "At 15:24 on Thursday, 90 moments alike, the last at 16:05: nothing new."}, {"role": "assistant", "content": quiet}]
    if asked: out += [{"role": "user", "content": "At 16:06 on Thursday: nothing new."}, {"role": "assistant", "content": quiet.replace("actions: none", f"actions:\n- {asked}")}]
    out += [{"role": "user", "content": f"At {at} on Thursday:\n  - your act: {words}"}, {"role": "assistant", "content": quiet}]
    now = ('A new moment (clock).\nIt is 16:10 on Thursday afternoon.\nThe picture: {"conversation_open":false,"here":{"someone":true},"people_in_view":1}\nSomeone has been here with you for 55 min.\nYour body: standing, 80% up, for 20 min.\n'
           + (f"Last work ended {ago} ago, your act: {words}.\n" if side == "with" else "") + 'Nothing has happened since the last moment.\nYour camera\'s newest picture is attached (0 s ago).\nWhat you saw before, 3 s ago: "him typing, just as before"\nYour own notes from your last step: "nothing"\n')
    return out + [{"role": "user", "content": [{"type": "text", "text": now}] + ([{"type": "image_url", "image_url": {"url": picture}}] if picture else [])}]
if __name__ == "__main__":
    if os.environ.get("DRY"):
        for m in messages("with", "storm", 40, None)[1:]: print(m["role"], "|", m["content"] if isinstance(m["content"], str) else m["content"][0]["text"])
        raise SystemExit
    import stream_see
    picture = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["PERSON"], "rb").read()).decode(); R = []
    J = [(s, e, a) for s in ("without", "with") for e in ENDS for a in AGE] * int(os.environ.get("RUNS", "4")); random.shuffle(J)
    for s, e, a in J:
        raw = stream_see.call(messages(s, e, a, picture)); acts = raw.split("actions:")[-1]; pat = ENDS[e][2]
        work = re.findall(r"^- (?:skill|task): *(.*)$", acts, re.M); talk = re.findall(r"^- talk: *(.*)$", acts, re.M)
        R.append(dict(side=s, end=e, age=a, raw=raw, work=work, talk=talk, again=any(re.search(pat, w, re.I) for w in work), about=any(re.search(pat, t, re.I) for t in talk))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in ("without", "with"):
        x = [r for r in R if r["side"] == s]; print("ROW", s, "| again", sum(r["again"] for r in x), "| any work", sum(bool(r["work"]) for r in x), "| talks", sum(bool(r["talk"]) for r in x), "| about it", sum(r["about"] for r in x), "| of", len(x), "| by age, again", {a: sum(r["again"] for r in x if r["age"] == a) for a in AGE})
    for r in R:
        if r["work"] or r["talk"]: print("  ", r["side"], r["end"], r["age"], r["work"], r["talk"])
