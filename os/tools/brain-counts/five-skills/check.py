"""Check the recorded request, execution, speech and controls. A missing recording fails the case."""
import base64
from datetime import datetime, timezone, timedelta
import json
from pathlib import Path
import sys


def expected(c):
    skill = c["skill"]
    if skill in ("mail","calendar"):
        return ["I'll check.",c["report"]]
    day = "tomorrow" if skill=="tomorrows-plan" else "today"
    lines = []
    for row in c["rows"]:
        if skill == "morning-mail":
            if row["subject"] == "Your verification code is 582663":
                continue
            person = row["from"].split("<")[0].strip().strip('"')
            lines.append("From "+person+(": "+row["subject"]+"." if row["subject"] else ", with no subject."))
        else:
            when = row["start"].get("dateTime")
            lead = "At "+when[11:16].lstrip("0") if when else "All day"
            lines.append(lead+", "+(row["summary"] or "an event with no title")+".")
    n = len(lines)
    if skill == "morning-mail":
        first = ["You have no recent mail.", "You have one recent mail."][n] if n<2 else f"You have {n} recent mails."
    else:
        first = [f"Nothing is on your calendar {day}.",f"You have one event {day}."][n] if n<2 else f"You have {n} events {day}."
    return [first,*lines]


def check(folder):
    c = json.loads((folder/"case.json").read_text())
    s = c["skill"]
    out = dict(skill=s, number=c["number"], switches=c.get("switches",False),folder=folder.name)
    issues = out["issues"] = []
    if not (folder/"record").exists():
        issues.append("no recording")
        return out
    rec = folder.parent/Path((folder/"record").read_text().strip()).name
    out["record"] = rec.name
    said,lines,requests,started,done,levels = [],[],[],set(),set(),[]
    skill_lines, ended, runs = [], [], []
    t0 = None
    secret = [value for row in c["rows"] for value in (row.get("subject"),row.get("summary"),"Hidden avocado","Hidden walnut") if value]
    leaked = set()
    marker_frames = 0
    with (rec/"rec.jsonl").open() as inp:
        for raw in inp:
            if '"recording":' in raw and t0 is None:
                t0 = datetime.fromtimestamp(json.loads(raw)["recording"]["recv_unix_ms"]/1000, timezone.utc)
            if '"world/state"' in raw and '"payload_b64"' in raw:
                content = base64.b64decode(json.loads(raw)["payload_b64"])
                if b"private_read" in content:
                    entries = json.loads(content).get("happened",{}).get("entries",[])
                    reads = [e["said"] for e in entries if e.get("said",{}).get("withheld")=="private_read"]
                    if not reads or any(r.get("app")!=s or r.get("text")!="" for r in reads):
                        leaked.add("incorrect private event")
                    marker_frames += 1
                if any(value.encode() in content for value in secret):
                    leaked.add("world/state")
            if not any(t in raw for t in ('"voice/line"', '"voice/said"', '"tasks/request"', '"tasks/progress"', '"skills/turn"', '"skills/run"', '"act/request"', '"act/progress"')):
                continue
            r = json.loads(raw)
            topic = r.get("header",{}).get("topic")
            if not topic:
                continue
            a = json.loads(base64.b64decode(r["payload_b64"]))
            if topic=="voice/line" and a.get("by") in ("lamp","skill"):
                lines.append(a["text"])
                if a["by"]=="skill":
                    if a.get("app")!=s or a.get("source")!="exact" or not a.get("private_read"):
                        issues.append("unexpected speaker")
                    skill_lines.append(a["ask"])
            if topic=="act/progress" and a["status"]=="done" and a["id"].startswith("skill.") and a.get("kind")=="speech":
                ended.append(a['id'])
            if topic=="act/request" and a.get("action",{}).get("kind")=="skill":
                runs.append(a["action"]["what"])
            if topic=="voice/said":
                if not a.get("finished"):
                    issues.append("cut")
                said.append(a["text"])
            if topic=="tasks/request":
                requests.append((a.get('skill'),a.get('words')))
            if topic=="tasks/progress":
                for row in a["tasks"]:
                    if row.get("skill") != s:
                        continue
                    if row["status"] == "started":
                        started.add(row["id"])
                    if row["status"] == "done" and row.get("note")==c["report"]:
                        done.add(row["id"])
            if topic=="act/request" and a.get("action",{}).get("what")=="turn_skills":
                levels.append(a["action"].get("args"))
    out.update(said=said,lines=lines)
    reads = [json.loads(x) for x in (folder/"reads.jsonl").read_text().splitlines()] if (folder/"reads.jsonl").exists() else []
    prompts = [json.loads(x)["body"] for x in (rec/"brain/model.asked.jsonl").read_text().splitlines()] if (rec/"brain/model.asked.jsonl").exists() else []
    if out["switches"]:
        out["levels"] = levels
        out["tools"] = [b["messages"][-1]["content"] for b in prompts if b["messages"][-1]["role"]=="tool"]
        if requests or reads:
            issues.append("unexpected read")
        return out
    want = expected(c)
    if s not in ("mail","calendar"):
        private = folder/"speaker-check"
        out["speaker"] = bits = private.read_text().splitlines() if private.exists() else []
        out["marked_world_frames"] = marker_frames
        if not marker_frames:
            issues.append("no withheld read in room")
        logs = list(rec.rglob("*.asked.jsonl"))
        out["requests_checked"] = {log.name: sum(1 for _ in log.open()) for log in logs}
        if not logs:
            issues.append("no model trace")
        for log in logs:
            content = log.read_bytes()
            if any(value.encode() in content for value in secret):
                leaked.add(log.name)
        questions = [str(b["messages"]) for b in prompts if "what was that just now" in str(b["messages"]).lower()]
        out["followup"] = any("you read aloud from a private account with "+s in q for q in questions)
        if not out["followup"]:
            issues.append("no neutral fact when asked")
        if leaked:
            issues.extend(sorted(leaked))
        if c.get("interrupt"):
            out["interrupt"] = True
            if not bits or len(bits)>=len(want) or set(bits)!={"true"} or any(lines):
                issues.append("no evidence of stopping part-way")
            return out
        if bits!=["true"]*len(want):
            issues.append("speaker input")
        want = [""]*len(want)
    if lines!=want or (s in ("mail","calendar") and said!=want):
        issues.append("wrong speech")
        out["want"] = want
    if s in ("mail","calendar"):
        if requests != [(s,c["request"])] or len(started)!=1 or done!=started:
            issues.append("job mismatched")
        if sum(c["report"] in str(b["messages"][-1]) for b in prompts)!=1:
            issues.append("wrong number of reports to talk")
    else:
        if runs!=[s] or len(skill_lines)!=len(want) or skill_lines!=ended:
            issues.append("skill did not finish exactly once")
        if requests or len(reads)!=1:
            issues.append("wrong read count")
        elif s!="morning-mail":
            first = datetime.fromisoformat(reads[0]["args"]["from"].replace("Z","+00:00"))
            if first.date()!=t0.date()+timedelta(days=int(s=="tomorrows-plan")):
                issues.append("wrong date")
        if any("Hidden avocado" in str(b) or "Hidden walnut" in str(b) for b in prompts):
            issues.append("private detail sent to model")
    return out


if __name__=="__main__":
    for root in sys.argv[1:]:
        for folder in sorted(Path(root).glob("five-*")):
            print(json.dumps(check(folder)))
