"""python3 -B test_called.py: each way a call can end, made up."""
import json, os, subprocess, sys, tempfile
import called

all_ = called.listed()
calls = [one for one in all_ if "-other" not in one["id"]]
assert (len(all_), len(calls)) == (32, 24) and len({one["id"] for one in all_}) == 32
assert {(one["voice"], one["into"]) for one in calls} == {(v, i) for v in called.VOICES for i in (2.0, 5.0)}, "each voice early and late"


def case(id_="called-01", score=0.95, words="Hey Lamp, what time is it?", open_=True, answer=True, line=True, talks=True):
    event = lambda at, t, **b: {"at": at, "t": t, "b": b}
    events = [event(9_000, "voice/state", state="speaking" if talks else "quiet")]
    events += [event(10_900, "name/heard", score=score)] if score else []
    if line:
        events += [event(10_200, "hearing/line", line="b"), event(12_300, "hearing/line", line="b", words=words, final=True), event(12_400, "call/verdict", line="b", settled=True, called={"open": open_})]
    events += [event(13_500, "voice/phrase", text="x")] if answer else []
    return {"id": id_, "said": [{"from": 1_000, "to": 3_000, "words": "a"}, {"from": 10_000, "to": 12_000, "words": "b"}], "events": events}


for how, one in {
    "answered": case(),
    "taken, no answer": case(answer=False),
    "no sound of the name": case(score=0, open_=False),
    "no line": case(line=False),
    "a weak sound, the name not written": case(score=0.6, words="Hey man", open_=False),
    "the name written, and not taken": case(score=0.6, open_=False),
    "a sure sound, and not taken": case(words="Hey man", open_=False),
    "it wasn't talking": case(talks=False),
}.items():
    assert called.read(one)[1] == how, (how, called.read(one))
with tempfile.TemporaryDirectory() as folder:
    with open(os.path.join(folder, "cases.jsonl"), "w") as file:
        for one in [case(), case("called-02", answer=False), case("called-04-other"), case("called-08-other", open_=False)]:
            file.write(json.dumps(one) + "\n")
    print_ = subprocess.run([sys.executable, "-B", "called.py", folder], capture_output=True, text=True, check=True).stdout
    assert "1 of 2 answered" in print_ and "1 of 2 taken" in print_ and "what time" not in print_, print_
print("each way a call can end is told apart, and the list has what it says")
