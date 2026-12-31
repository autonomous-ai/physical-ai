#!/usr/bin/env python3
"""A piece of an act that wasn't done: does the whole act say so in the world's list? (Reviewer 6, 8255355777 on #13331, 31 December: `move.drawn` is no longer told by itself.) No model, no word printed.

    python3 -B -I pieces.py RECORDED WORLD
    python3 -B -I pieces.py --test

RECORDED: rows {"t", "at", "b"} of the hour with `act/progress`. WORLD: what `pai-world replay --whole` wrote, rows with `payload_b64`.
A piece is an end in `act/progress` whose own id isn't in the list and whose `cause` is another act's id.
- **owned up to:** the whole act stands there as anything but `did`, or names a piece in `undone`
- **hidden:** the piece wasn't done and the whole act reads `did` and names none. **Bar: 0**
- **no whole act:** nothing in the list has the piece's `cause`. *A second sentence of the lamp's words is one such: its words stand under `said`.* For `move.drawn` the bar is 0 as well"""
import base64, collections, json, pathlib, sys, tempfile  # noqa: E401

DONE = ("done",)


def count(recorded, world):
    ends, list_ = {}, {}
    with open(recorded) as rows:
        for row in rows:
            if '"act/progress"' in row[:40]:
                b = json.loads(row)["b"]
                if b.get("status") in ("done", "stopped", "failed", "refused", "dropped"):
                    ends[b["id"]] = b
    with open(world) as rows:
        for row in rows:
            told = json.loads(row).get("payload_b64")
            for entry in (json.loads(base64.b64decode(told)).get("happened") or {}).get("entries") or [] if told else []:
                if "went" in entry:
                    list_[entry.get("ref")] = entry["went"]
    out = collections.Counter()
    for id_, b in ends.items():
        if id_ in list_ or not b.get("cause"):
            continue
        whole, done = list_.get(b["cause"]), b["status"] in DONE
        how = "no whole act" if whole is None else "done" if done else "owned up to" if whole.get("outcome") != "did" or whole.get("undone") else "HIDDEN"
        out[b.get("what"), how] += 1
    return out


def show(out):
    hows = ("done", "owned up to", "HIDDEN", "no whole act")
    print("| the piece | " + " | ".join(hows) + " |\n|---|" + "---:|" * len(hows))
    for what in sorted({what for what, _ in out}, key=str):
        print(f"| {what} | " + " | ".join(str(out[what, how]) for how in hows) + " |")


def test():
    end = lambda i, cause, status: json.dumps({"t": "act/progress", "at": 1, "b": {"id": i, "cause": cause, "what": "move.drawn", "status": status}})  # noqa: E731
    went = [{"ref": "a", "went": {"outcome": "did"}}, {"ref": "b", "went": {"outcome": "cut"}}, {"ref": "c", "went": {"outcome": "did", "undone": [{"what": "move"}]}}]
    with tempfile.TemporaryDirectory() as folder:
        one, two = pathlib.Path(folder, "r"), pathlib.Path(folder, "w")
        one.write_text("\n".join([end("1", "a", "done"), end("2", "a", "stopped"), end("3", "b", "stopped"), end("4", "c", "stopped"), end("5", "z", "done"), end("a", "q", "done")]))
        two.write_text(json.dumps({"payload_b64": base64.b64encode(json.dumps({"happened": {"entries": went}}).encode()).decode()}))
        out = count(one, two)
    assert out == {("move.drawn", "done"): 1, ("move.drawn", "HIDDEN"): 1, ("move.drawn", "owned up to"): 2, ("move.drawn", "no whole act"): 1}, out
    print("test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(count(*sys.argv[1:3]))
