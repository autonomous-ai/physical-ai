"""Print 20 offline talk requests. Output contains model inputs only, no tool executes."""

import copy
import json
from pathlib import Path

TASKS = (
    "wait for the oak download and save its size",
    "list the files in the project folder",
    "make a new folder for the drawings",
    "count the lines in the draft",
    "save a copy of the notes",
    "put the rehearsal dates in a table",
    "find the biggest photo in the album",
    "tell me how many pages the script has",
    "make a thumbnail of the new poster",
    "sort the shopping list by aisle",
    "put today's logs in an archive",
    "check the spelling in the invitation",
    "run the unit tests and show me any failures",
    "add one line to the test journal",
    "export the schedule as a PDF",
    "combine the three sketches into one image",
    "rename the draft from blue to green",
    "check the totals in the sample budget",
    "turn the notes into a short checklist",
    "start the build and tell me when it finishes",
)


def requests():
    source = json.loads(Path(__file__).with_name("unconfirmed.json").read_text())
    system, user, assistant, result = source["messages"]
    assert user["content"] == "Yes, go ahead."
    assert system["content"].count(TASKS[0]) == 2
    assert json.loads(result["content"])["state"] == "unconfirmed"
    call = assistant["tool_calls"][0]
    assert call["function"]["name"] == "start_agent_task"
    assert result["tool_call_id"] == call["id"]
    assert len(set(TASKS)) == 20
    for task in TASKS:
        body = copy.deepcopy(source)
        messages = body["messages"]
        for entry in (messages[0], messages[2]["tool_calls"][0]["function"]):
            key = "content" if "content" in entry else "arguments"
            assert TASKS[0] in entry[key]
            entry[key] = entry[key].replace(TASKS[0], task)
        yield body


if __name__ == "__main__":
    for request in requests():
        print(json.dumps(request, ensure_ascii=False))
