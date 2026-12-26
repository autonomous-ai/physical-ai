"""#12992 8102250771 §5. Run on the Qwen bench with CHAT_URL and CHAT_KEY.

python3 os/tools/brain-counts/six-calls.py --run
Without --run this prints the paired invented inputs offline. 20 requests
maximum per run. Words absent (None) never reach the model, even with a score.
These are isolated fragments, not a reconstruction of a recording. Supply the
six signed offsets and the complete transcriptions when those are available.
"""
import argparse
import json
import os
from pathlib import Path
import re
import urllib.request

MIND = Path(__file__).resolve().parents[2] / "crates/mind/src"
SCORES = [0.894, 0.8997, 0.765, 0.867, 0.729, 0.865]
WORDS = ["Hey, mom.", "Hey, mom.", "Hey, man.", "Hey, man.", None, "I'll take it."]
# 7d27dcac59 and 76cedb1941 have the same for_me*.md files.
OLD = ("The start of what was just said sounded much like your name: {score} of 100, "
       "and from 90 you are sure. So a name at the start of its words may be yours, "
       "written down wrong: that happens often. Or it was somebody's name that sounds like yours.")
NEW = ("{} ms {when} the start of this line, the sound detector scored your name {score} "
       "of 100. Someone may have called you there even if the words were written wrong. "
       "Your name can also sound like part of what people say to each other.")


def told(words, ms, score, version):
    text = "Said before, oldest first:\\n- nothing\\n"
    if score is not None:
        when = "before" if ms < 0 else "after"
        text += (OLD if version == "7d27dcac59" else NEW).format(
            abs(ms), score=int(score * 100 + 0.5), when=when) + "\\n"
    return text + "Just now, somebody said: " + json.dumps(words, ensure_ascii=False)


def ask(system, words):
    url = os.environ["CHAT_URL"]
    if "/qwen/" not in url.lower() or not url.startswith("https://"):
        raise SystemExit("Use only the HTTPS Qwen chat completions route")
    data = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none",
            "temperature": 0, "max_tokens": 12,
            "messages": [{"role": "system", "content": system},
                         {"role": "user", "content": words}]}
    request = urllib.request.Request(url, json.dumps(data).encode(), {
        "Authorization": "Bearer " + os.environ["CHAT_KEY"],
        "Content-Type": "application/json", "User-Agent": "curl/8"})
    with urllib.request.urlopen(request, timeout=30) as response:
        answer = json.load(response)["choices"][0]["message"]["content"] or ""
    match = re.search("[A-Za-z]+", answer)
    word = match.group().lower() if match else ""
    return word if word in ("lamp", "person", "phone", "self", "pet", "radio") else "invalid"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--yours-first", action="store_true", help="use the talk judge's question on Qwen")
    parser.add_argument("--offsets", type=int, nargs=6, default=[0] * 6, help="signed detector offsets in ms")
    parser.add_argument("--lines", type=Path, help="JSON array of six public synthetic reader outputs, null for missing")
    args = parser.parse_args()
    lines = json.loads(args.lines.read_text()) if args.lines else WORDS
    if len(lines) != 6 or any(s is not None and (not isinstance(s, str) or not s.strip()) for s in lines):
        parser.error("expected six lines, null for no transcript")
    system = (MIND / ("for_me_yours.md" if args.yours_first else "for_me.md")).read_text().rstrip()
    if NEW not in (MIND / "for_me.rs").read_text():
        parser.error("run on customize/six-calls")
    for version in ("7d27dcac59", "76cedb1941"):
        for with_sound in (True, False):
            correct = 0
            for i, (s, w, ms) in enumerate(zip(SCORES, lines, args.offsets), 1):
                sound = s if with_sound else None
                text = told(w, ms, sound, version) if w is not None else None
                if not args.run:
                    print(version, i, sound, repr(text))
                    continue
                verdict = ask(system, text) if text else "closed-before-judge"
                print(version, i, sound, verdict, flush=True)
                correct += verdict != "invalid" and ((verdict == "lamp") == with_sound)
            if args.run:
                print(version, "calls taken" if with_sound else "controls left alone", correct, "/ 6")


if __name__ == "__main__":
    main()
