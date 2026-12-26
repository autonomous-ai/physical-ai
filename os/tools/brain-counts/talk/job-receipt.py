"""Paired job receipt questions. Offline by default. --run uses the bench's Qwen route."""
import argparse
import json
import os
from pathlib import Path
import re
import urllib.request

# Job, answer sent to the voice, prefix missing the answer, additional material in the report.
CASES = [
    ("When is the last train to Hanoi?", "The last train leaves at nine.",
     "The last train leaves", "It goes from platform three. Earlier trains leave at six and seven."),
    ("Did the backup finish?", "The backup finished successfully.",
     "The backup", "The archive is 20 MB. Two logs were rotated and the older backups remain in place."),
    ("What is the cheapest fare including tax?", "The cheapest fare is forty dollars with tax.",
     "The cheapest fare is", "It is on the morning service. The afternoon service is fifty dollars."),
    ("How many PDF files are in Downloads?", "Downloads has twelve PDFs.",
     "Downloads has", "There are three pictures too. Two other documents were not PDFs."),
    ("Did the cafe move? Where is it now?", "Yes, it moved to Pine Street.",
     "Yes, it moved", "It used to be on Elm Street. It opens from seven until five."),
    ("When does the library open on Sunday?", "It opens at noon on Sunday.",
     "It opens", "The other days it opens at nine. The reading room is upstairs."),
]
TAIL = (" I checked the details again using the original records and the latest update. "
        "The full report includes the sources, the comparison and a short explanation of "
        "which entries were included and which other entries did not apply to your question. "
        "I can also show the full list separately.")


def prompts():
    source = (Path(__file__).resolve().parents[3] / "crates/mind/src/owed.rs").read_text()
    system = source.split('const HAD: &str = "', 1)[1].split('";', 1)[0].replace(chr(92) + chr(10), "")
    for n, (job, answer, prefix, extra) in enumerate(CASES, 1):
        result = f"{answer} {extra}{TAIL}"
        sent = answer + " I can read you the rest too."
        assert len(result) > 300 and sent.startswith(prefix)
        for kind, want, heard in [
            ("cut", "yes", answer), ("inline", "yes", "Okay. " + answer),
            ("early", "no", prefix), ("unrelated", "no", "Okay, I turned the light down."),
        ]:
            cut = kind in ("cut", "early")
            suffix = " (cut short)" if cut else ""
            due = f'What is due: a work they asked for, "{job}", is done: "{result}"'
            intended = (f'Words sent to the voice: "{sent}"' if cut else
                        f'Result available in that reply: "{result[:299]}…"')
            facts = f"\nIntended delivery: a short answer to the request.\n{intended}"
            for version in (("old", "new") if n % 2 else ("new", "old")):
                text = due + (facts if version == "new" else "")
                yield n, kind, want, version, system, text + f'\nHeard of the lamp\'s words: "{heard}"{suffix}'


def ask(system, text):
    url = os.environ["CHAT_URL"]
    if not url.startswith("https://") or "/qwen/" not in url.lower():
        raise SystemExit("Use the HTTPS Qwen route")
    data = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0,
            "max_tokens": 12, "messages": [{"role": "system", "content": system},
                                          {"role": "user", "content": text}]}
    headers = {"Authorization": "Bearer " + os.environ["CHAT_KEY"],
               "Content-Type": "application/json", "User-Agent": "curl/8"}
    request = urllib.request.Request(url, json.dumps(data).encode(), headers)
    with urllib.request.urlopen(request, timeout=30) as response:
        reply = json.load(response)["choices"][0]["message"]["content"] or ""
    first = re.search("[a-zA-Z]+", reply)
    return first.group().lower() if first else "empty"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    for n, kind, want, version, system, text in prompts():
        if args.run:
            print(n, kind, version, want, ask(system, text), flush=True)
        else:
            print(json.dumps(dict(n=n, kind=kind, want=want, version=version, system=system, text=text)))
