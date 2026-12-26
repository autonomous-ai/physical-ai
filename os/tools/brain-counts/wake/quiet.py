"""Ten ordinary reminders on the same unanswered-call prompts. A person works on quietly.
Use --follow to continue while quiet. Review every action, including ordinary talk, for a wake-up.
"""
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


def controls(rows, later):
    assert len(rows) == len(ORDINARY)
    for row, words in zip(rows, ORDINARY):
        original = row["messages"][-1]["content"].split('you said: "', 1)[1].split('"', 1)[0]
        for step in range(1, 6):
            messages = row["messages"] if step == 1 else later[row["pair"], step]
            for m in messages:
                m["content"] = m["content"].replace(original, words).replace(
                    '{"people_in_view":0}', '{"people_in_view":1}\nThey are at the desk working quietly.')
            joined = " ".join(m["content"] for m in messages)
            assert words in joined and original not in joined, (original, joined)
            assert "working quietly" in str(messages) and "wake_again" in str(messages)


if __name__ == "__main__":
    print("Ordinary reminders while working. Expected wake_again: 0/10.")
    count.main(controls)
