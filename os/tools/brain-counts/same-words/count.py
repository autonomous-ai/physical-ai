"""The very same words once more: is there a reason? Thirty questions, as `pai-mind` asks them (`same_words.md`).

    cd os && cargo test -p pai-mind --lib same_words_count -- --nocapture > LOG; python3 count.py --from-log LOG     takes them anew
    python3 count.py --check                                       no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 count.py [--times 3]           our Qwen; 30 calls each time. URL, KEY, MODEL: another

Bars: of ten word-for-word repeats ten are held back; of ten greetings of somebody who came back ten are said; of ten warnings of something that
goes on ten are said. An answer that is neither yes nor no counts as a miss: on the lamp it holds a remark back and lets a warning out."""
import argparse, collections, json, os, pathlib, re, sys, time, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
CASES = HERE / "cases.jsonl"
PROMPT = HERE.parents[2] / "crates/mind/src/same_words.md"
MODELS = HERE.parents[2] / "deploy/robots/lamp/models"
WANT = {"repeat": "no", "greeting": "yes", "warning": "yes"}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from-log", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--times", type=int, default=3)
    args = p.parse_args()
    if args.from_log:
        rows = [row.split("SAME ", 1)[1] for row in args.from_log.read_text(encoding="utf-8").splitlines() if "SAME {" in row]
        CASES.write_text("\n".join(rows) + "\n", encoding="utf-8")
    cases = [json.loads(row) for row in CASES.read_text(encoding="utf-8").splitlines()]
    assert collections.Counter(case["kind"] for case in cases) == {"repeat": 10, "greeting": 10, "warning": 10}
    assert all(case["system"] == PROMPT.read_text(encoding="utf-8").rstrip() for case in cases), "the prompt has changed: take the cases anew"
    _, qwen, base = next(line.split()[:3] for line in MODELS.read_text().splitlines() if line.startswith("pai-thought "))
    model, url = os.environ.get("MODEL", qwen), os.environ.get("URL", base)
    print("model", model, "|", len(cases), "questions")
    if args.check or args.from_log:
        for kind in WANT:
            print("---", kind, "\n" + next(case for case in cases if case["kind"] == kind)["messages"][-1]["content"])
        return
    key, right, late = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"], collections.Counter(), 0
    for _ in range(args.times):
        for case in cases:
            messages = case["messages"]
            if messages[0]["role"] != "system":
                messages = [{"role": "system", "content": case["system"]}, *messages]
            body = {"messages": messages, "model": model, "temperature": 0.3, "reasoning_effort": "none", "stream": False}
            request = urllib.request.Request(url.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                             {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
            began = time.monotonic()
            with urllib.request.urlopen(request, timeout=30) as response:
                said = json.load(response)["choices"][0]["message"]["content"]
            late += time.monotonic() - began > 1
            word = (re.findall(r"\w+", said.lower()) or [""])[0]
            right[case["kind"]] += word == WANT[case["kind"]]
            if word != WANT[case["kind"]]:
                print("MISS", case["kind"], case["n"], "wanted", WANT[case["kind"]], "said", said.strip()[:60])
    print(" · ".join(f"{kind} {right[kind]} of {10 * args.times}" for kind in WANT), f"· over a second: {late}")


if __name__ == "__main__":
    sys.exit(main())
