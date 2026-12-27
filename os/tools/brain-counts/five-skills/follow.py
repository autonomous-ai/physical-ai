"""Continue the five actual lamp_help calls on two versions of the account notes.
Run with URL, KEY and MODEL as for choose.py. Never execute a model action.
"""
from pathlib import Path
import json
import os
import re
import sys
import tomllib
import urllib.request

HERE = Path(__file__).resolve().parent
FAQ = HERE.parents[3]/"skills/faq"
# Topics are the tool arguments returned to the first five "what" questions, not guesses.
TOPICS = {"mail":"abilities","calendar":"skills","morning-mail":"abilities",
          "morning-agenda":"abilities","tomorrows-plan":"skills"}


def note(topic, extra):
    notes=FAQ/"knowledge.md" if extra else HERE/"old.md"
    body=notes.read_text().split("## "+topic+"\n")[1].split("\n## ")[0]
    body="\n".join(line for line in body.splitlines() if not line.startswith("<!--")).strip()
    assert len(body.encode())<=2400
    names=list(dict.fromkeys(re.findall(r"`([a-z0-9-]+)`",body)))
    if names:
        body+="\n\nOn this lamp now, of the skills named above: "+("; ".join(n+" is on" for n in names))+"."
    return tomllib.loads((FAQ/"skill.toml").read_text())["do"][0]["say"]+"\n\n"+body


def follow(skill, topic, extra):
    label=skill.replace("-"," ") if "-" in skill else skill+" skill"
    if skill=="tomorrows-plan":
        label="tomorrow's plan"
    call={"id":"ask1","type":"function","function":{"name":"lamp_help","arguments":json.dumps({"topic":topic})}}
    return [{"role":"user","content":"What does your "+label+" do for me?"},
            {"role":"assistant","content":None,"tool_calls":[call]},
            {"role":"tool","tool_call_id":"ask1","content":json.dumps({"ok":True,"state":"started","next":note(topic,extra)})}]


def questions():
    base=json.loads((HERE/"base.json").read_text())
    for i,(s,topic) in enumerate(TOPICS.items()):
        for extra in (False,True)[::(-1 if i%2 else 1)]:
            yield "help","new" if extra else "base",s,base,follow(s,topic,extra)


def send(base, messages):
    body={k:v for k,v in base.items() if k not in ("stream","stream_options")}
    body.update(model=os.environ["MODEL"],max_tokens=400,messages=[base["messages"][0],*messages])
    if "--check" in sys.argv:
        return {}
    request=urllib.request.Request(os.environ["URL"],json.dumps(body).encode(),
        {"Authorization":"Bearer "+os.environ["KEY"],"User-Agent":"brain-counts/1.0","Content-Type":"application/json"})
    with urllib.request.urlopen(request,timeout=60) as resp:
        result=json.load(resp)
    msg=result["choices"][0]["message"]
    return {"said":msg.get("content"),"calls":[c["function"] for c in msg.get("tool_calls") or []],
            "model":result.get("model"),"usage":result.get("usage")}


if __name__=="__main__":
    misses=0
    for n,version,skill,base,messages in questions():
        try:
            output=send(base,messages)
        except (OSError,KeyError,IndexError,ValueError) as err:
            misses+=1
            output={"error":type(err).__name__,"status":getattr(err,"code",None)}
        else:
            misses=0
        print(json.dumps(dict(n=n,version=version,skill=skill,**output)),flush=True)
        if misses==2:
            break
