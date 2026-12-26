"""Every scheduled handover, including interruptions."""
import json
from pathlib import Path
import sys

root,dest=map(Path,sys.argv[1:])
rows=[]
for n in range(1,33):
    files=list(root.rglob(f'{n}.result.json'))
    row=json.loads(files[0].read_text()) if len(files)==1 else dict(case=n,misses=['missing or repeated'])
    assert row['case']==n
    print(n,row.get('test','?'),row['misses'] or 'observed',row.get('observation',{}).get('switch'))
    rows.append(row)
dest.mkdir(exist_ok=True,parents=True)
(dest/'results.json').write_text(json.dumps(rows,indent=2)+'\n')
for base in range(0,32,4):
    group=rows[base:base+4]
    print(group[0].get('test','?'),sum(not x['misses'] for x in group),'of 4')
