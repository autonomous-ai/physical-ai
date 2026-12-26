"""Keep every case in the denominator, including a crashed or absent worker."""
from pathlib import Path
import json
import sys

root,output=map(Path,sys.argv[1:])
rows=[]
for n in range(1,65):
    files=list(root.rglob(str(n)+'.result.json'))
    row=json.loads(files[0].read_text()) if len(files)==1 else dict(case=n,misses=['missing or repeated result'])
    assert row['case']==n
    print(n,row.get('test','unknown'),row['misses'] or 'observed')
    for part in row.get("parts", []):
        print("  ",part["part"], "tool", [t.get("why",t.get("ok")) for t in part["tools"]],
              "mouth", [x["moving"] for x in part["lips"]],
              "ms/frames/world", [(b["ms"],b["frames"],b["world"] if b["found"] else None) for b in part["binding"]],
              "same",part["same_track"],"gap",part["gap"],"turned",part["turned"],
              "stamp",bool(part["stamp"]), "names",part["names"], "words", part["replies"],
              "handover",part.get("handover","-"), "overlap",part.get("lean",{}).get("overlap","-"))
    rows.append(row)
output.mkdir(parents=True,exist_ok=True)
(output/'results.json').write_text(json.dumps(rows,indent=2)+'\n')
print('Observed',sum(not row['misses'] for row in rows[:20]),'of 20, scripted model on virtual lamp')

from collections import Counter
for start in range(20,60,4):
    print(rows[start].get('test','missing'), Counter(r.get('outcome','missing') for r in rows[start:start+4]))
for start in (60,62):
    print(rows[start].get('test','missing'), Counter(r.get('outcome','missing') for r in rows[start:start+2]))
