"""Run the real pai-services read against a mailbox and calendar made of invented facts."""
import datetime
import json
from pathlib import Path
import subprocess
import sys

PEOPLE = ["Tina","Sam","Mai","Kai","Dora","Ezra","Hugo","Tuan","Will","Ivy"]
TITLES = ["Red bridge","Green house","Blue train","Tall trees","River walk","Paper boats","Summer fair","Winter tea","Tiny garden","Sunrise trip"]


def compose(skill, number):
    owner = skill in ("mail","calendar")
    mail = skill in ("mail","morning-mail")
    tomorrow = skill == "tomorrows-plan"
    day = datetime.date(2026,12,27) + datetime.timedelta(days=tomorrow)
    rows = []
    for i in range([1,2,0,3,1,2,1,2,3,5][number]):
        k = (number+i)%10
        title = TITLES[k]
        if mail:
            row = {"from": PEOPLE[k]+" <friend@example.test>", "subject":title,"snippet":"Hidden avocado"}
            if number == 4:
                row["subject"] = ""
            if number == 5:
                row["from"] = '"'+PEOPLE[k]+'" <friend@example.test>'
            if number == 7 and i == 1:
                row.update(subject="Your verification code is 582663",snippet="Do not share this verification code.")
        else:
            start = {"dateTime":f"{day}T{9+i:02}:30:00Z"}
            if number in (4,8) and i == 0:
                start = {"date":str(day)}
            if number == 6:
                title = ""
            row = dict(id=f"event{i}",summary=title,start=start,description="Hidden avocado",location="Hidden walnut")
        rows.append(row)
    args = (dict(service="gmail",what="recent",count=5) if mail else
            dict(service="google_calendar",what="events",count=10,
                 **{"from":str(day)+"T00:00:00Z","to":str(day+datetime.timedelta(days=1))+"T00:00:00Z"}))
    return dict(owner=owner,call=dict(op="call",name="service_read",args=args),rows=rows)


def summary(skill, items):
    if skill == "mail":
        if not items:
            return "You have no recent mail."
        first = items[0]
        name = first["from"].split("<")[0].strip().strip('"')
        title = first.get("subject")
        return f"{name} wrote about {title}." if title else f"{name} wrote without a subject."
    if not items:
        return "Nothing is on your calendar today."
    first = items[0]
    name = first.get("summary") or "An untitled event"
    when = "all day" if 'date' in first['start'] else "at "+first["start"]["dateTime"][11:16]
    return f"{name} {when}."


def main():
    out = {}
    for skill in ("mail","calendar","morning-mail","morning-agenda","tomorrows-plan"):
        out[skill] = []
        for number in range(10):
            query = compose(skill,number)
            answer = json.loads(subprocess.check_output([sys.argv[1]],input=json.dumps(query),text=True))
            assert answer.get("ok"), answer
            items = answer["result"]["quoted"]
            if skill == "morning-mail" and number == 7:
                assert sum(isinstance(x,dict) for x in items) == 1 and "582663" not in str(items), items
            report = summary(skill,items) if query['owner'] else None
            out[skill].append(dict(**query,answer=answer,report=report))
    Path(__file__).with_name("accounts.json").write_text(json.dumps(out,indent=1)+"\n")


if __name__ == "__main__":
    main()
