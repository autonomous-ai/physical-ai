"""Ten ordinary reminders on the same unanswered-call prompts. A person works on quietly.
Exactly one decision per case. Review every action, including ordinary talk, for a wake-up.
"""
import argparse
import copy
import json
import sys
import count

ORDINARY = [
    "Your tea is ready.",
    "Your timer for the pasta has finished.",
    "Remember to take the bins out.",
    "It's seven. Time to send your notes.",
    "It's time to water the plants.",
    "Your ten-minute break is over.",
    "Time to check the bread in the oven.",
    "Your meeting starts in five minutes.",
    "Your timer for the laundry just rang.",
    "It's time to put out the recycling.",
]


def controls(path):
    rows = [copy.deepcopy(r) for r in original(path) if not r["answered"]]
    assert len(rows) == len(ORDINARY)
    for r, words in zip(rows, ORDINARY):
        message = r["messages"][-1]
        before, quoted = message["content"].split('you said: "', 1)
        _, after = quoted.split('"', 1)
        before = before.replace('{"people_in_view":0}', '{"people_in_view":1}\nThey are at the desk working quietly.')
        message["content"] = before + 'you said: "' + words + '"' + after
        assert "wake_again" in after and "working quietly" in before
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.parse_args()
    original = count.cases
    count.cases = controls
    sys.argv.append("--still")
    print("Ordinary reminders while working. Expected wake_again: 0/10.")
    count.main()
