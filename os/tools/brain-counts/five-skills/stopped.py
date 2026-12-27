"""A stop during each invented requested report. Keep one row even for a missing capture."""
from pathlib import Path
import json,sys,base64

def check(root,skill):
    row=dict(skill=skill,cut=False,issues=["missing recording"])
    for path in root.glob('five-*/case.json'):
        c=json.loads(path.read_text())
        if c['skill']!=skill or not (path.parent/'record').exists():continue
        log=root/Path((path.parent/'record').read_text().strip()).name/'rec.jsonl'
        if not log.exists():continue
        hearing=[]; lines=[]; began=[]; jobs=[]
        for raw in log.open():
            if not any(x in raw for x in ['"hearing/line"','"voice/line"','"voice/said"','"tasks/request"']):continue
            packet=json.loads(raw)
            if not packet.get("payload_b64"):continue
            h=packet["header"]; data=json.loads(base64.b64decode(packet["payload_b64"]))
            if h['topic']=='hearing/line' and 'stop that' in str(data).lower():hearing.append(h['at_us'])
            if h['topic']=='voice/said' and 'Sunrise trip' in data['text']:began.append(h['at_us'])
            if h['topic']=='voice/line':lines.append([h['at_us'],data.get('text',''),data.get('cut',False)])
            if h['topic']=='tasks/request':jobs.append(data.get("skill"))
        issues=[]
        report=[l for l in lines if 'Sunrise trip' in l[1]]
        if jobs!=[skill]:issues.append('wrong job count')
        if len(hearing)!=1:issues.append('stop not heard once')
        if len(began)!=1 or len(report)!=1 or not report[0][2]:issues.append('no single cut report')
        if hearing and began and not began[0]<hearing[0]:issues.append('stop before report')
        if len(lines)!=2:issues.append('other speech')
        return dict(skill=skill,cut=not issues,issues=issues,lines=lines,stop=hearing,started=began,jobs=jobs)
    return row

for skill in ["mail","calendar"]:
    print(json.dumps(check(Path(sys.argv[1]),skill)))
