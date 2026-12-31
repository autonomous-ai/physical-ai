"""A computer agent asks twice through pai-tasks. The same agent gets both replies."""
import json
import re
import shutil
import sys

from plays import Lamp


def run(lamp):
    request = {"op": "start", "guard": lamp.guard(), "on": "computer 1", "words": "MARKED_JOB WORKS0.4",
               "cause": "line-1", "tell": False, "occasion": {"origin": "Person", "context": {"then": "summary"}}}
    started = lamp.ask(request)
    assert started.get("ok"), started
    previous = 0
    for text, reply in (("Which folder?", "Photos."), ("Which day?", "Monday."), ("Filed. Want help with anything else?", None)):
        def news():
            return next((w for w in lamp.progress().get("tasks", []) if w["id"] > previous and w.get("untold")), None)
        work = lamp.wait(news, "no news")
        previous = work["id"]
        word = work["untold"]
        assert work["note"] == text
        assert work["status"] == ("started" if reply else "done")
        if reply:
            assert work["waits_for"] == "person" and work["asks"] == word
        result = lamp.ask({"op": "get_observation", "id": previous, "observation_id": word})
        assert result["data"]["answer"] == text and result["waiting"] == bool(reply), result
        told = lamp.ask({"op": "work_told", "store_id": lamp.progress()["store_id"], "id": previous, "word": word})
        assert told.get("told"), told
        if reply == "Photos.":
            lamp.end()
            lamp.start()
            lamp.wait(lambda: any(w["id"] == previous and w.get("asks") == word
                                  and "untold" not in w for w in lamp.progress().get("tasks", [])),
                      "the question was lost or offered twice after restart")
        if reply:
            # Use the lamp's boot clock, the same one checked on the reply.
            answer = {"op": "answer_ask", "id": previous, "word": word, "words": reply,
                      "yes": True, "line_us": result["observation"]["last_seen"]["monotonic_ms"] * 1000}
            result = lamp.ask(answer)
            assert result.get("answered"), result
            assert not lamp.ask(answer).get("answered")
        else:
            assert "waits_for" not in work
    with open(lamp.path("home", "calls.jsonl")) as calls:
        turns = [a for a in (json.loads(line)["args"] for line in calls) if a[0] in ("new", "reply")]
    assert [a[0] for a in turns] == ["new", "reply", "reply"]
    # The scripted computer accepts replies only to an agent it actually started.
    assert turns[1][3] == turns[2][3]
    assert turns[1][-1].startswith("Photos.") and turns[2][-1].startswith("Monday.")
    marks = [re.findall(r"\[waiting:[0-9a-f]{8}\]", " ".join(a)) for a in turns]
    assert all(len(m) == 1 for m in marks) and len({m[0] for m in marks}) == 3
    print("One agent, two questions, two replies, one completed job.")


if __name__ == "__main__":
    lamp = Lamp(sys.argv[1], answer_ended=True)
    try:
        run(lamp)
    finally:
        lamp.end()
        shutil.rmtree(lamp.dir)
