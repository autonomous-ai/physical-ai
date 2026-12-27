"""python3 -B -I open_talks_test.py: four made talks, one whole and one of each kind that stays open."""
import contextlib, importlib.util, io, json, os, tempfile

spec = importlib.util.spec_from_file_location("open_talks", os.path.join(os.path.dirname(os.path.abspath(__file__)), "open_talks.py"))
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


def talk(ask, begins, to, heard, ends):
    says = {"of": ask, "at": 0, "words": "a secret", "from": 0}
    yield begins, "voice/saying", says
    if to:
        yield begins + 0.2, "voice/saying", {**says, "to": to}
    for sample in range(480, heard + 1, 480):
        yield begins + sample / 24_000, "speaker/played", {"of": ask, "from": sample - 480, "to": sample}
    yield ends, "act/progress", {"id": ask, "kind": "speech", "status": "stopped", "why": "user_interrupted"}


made = [*talk("whole", 10, 24_000, 24_000, 11.1), *talk("service", 20, None, 24_000, 212), *talk("lost", 300, 48_000, 24_000, 340), *talk("open", 400, 24_000, 24_000, 592)]
with tempfile.TemporaryDirectory() as folder:
    with open(os.path.join(folder, "bus.jsonl"), "w") as out:
        out.writelines(json.dumps({"t": topic, "at": (1.79e9 + at) * 1000, "b": body}) + "\n" for at, topic, body in sorted(made, key=lambda x: x[0]))
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        tool.main([folder], 5)
said = said.getvalue()
assert "4 talks sounded, 3 stood still" in said, said
for ask, why in (("service", "the voice's service"), ("lost", "a lost report"), ("open", "nobody closed it")):
    assert any(f"| {ask} |" in line and line.endswith(f"| {why} |") for line in said.split("\n")), (ask, said)
assert "secret" not in said
print("ok")
