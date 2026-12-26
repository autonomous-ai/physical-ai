"""One real enrolment on each hosted worker and eight isolated returns."""
import json
import os
from pathlib import Path
import runpy
import sys
import traceback

cases=[
    ('case 15',600,False,False),
    ('one missing look',200,False,False),
    ('turned stranger',200,False,True),
    ('different track',1800,False,False),
    ('same person',200,True,False),
    ('turned owner',200,True,True),
    ('uninterrupted overlap',0,False,False),
    ('behind the shutter',600,False,False),
]


def check(p,gap,owner,turn):
    d=p.get('switch',{})
    misses=[]
    if not p['consistent'] or not p['ended'] or not p['began'] or not p['replies']:
        misses.append('incomplete meeting')
    if not d or not d['checked'] or not d['named_before']:
        return misses+['prior recognition or transition missing']
    if d['gap_frames']*200!=gap or d['same']!=(gap<1500):
        misses.append('wrong gap or track history')
    expected='owner' if owner else 'stranger'
    if d['role']!=expected or d['first_kind']!=expected:
        misses.append('sample missing or wrong person')
    if turn and d['first_sample'] is not None and d['first_sample']<4400:
        misses.append('turned face yielded a sample')
    if d['meeting'] is None or not 0<=d['meeting']<=600:
        misses.append('late or missing setup')
    if p['tools']:
        misses.append('unexpected tool request')
    if owner:
        if not p['stamp'] or d['first_named'] is None:
            misses.append('owner lost')
        elif d['first_sample'] is None or min(d['stamp'],d['first_named'])<d['first_sample']:
            misses.append('owner named before fresh match')
    else:
        if d['first_named'] is not None:
            misses.append('prior name in World after replacement')
        if p['stamp']:
            misses.append('step completed for stranger')
    return misses


def main(worker):
    root=Path(os.environ['PHONE_ROOT'])
    h=runpy.run_path(str(Path(__file__).with_name('hard-faces.py')))
    def read(folder):
        return json.loads((root/folder/'summary.json').read_text())
    try:
        first=h['play'](15,'enrol')
        enrol=read(first)
        faults=h['judge'](dict(case=15,parts=[enrol]))
        if faults:
            raise RuntimeError(str(faults))
    except Exception:
        traceback.print_exc()
        first=None
    for i,(label,gap,owner,turn) in enumerate(cases):
        n=1+worker+4*i
        row=dict(case=n,test=label,worker=worker)
        try:
            if not first:
                raise RuntimeError('enrolment not verified')
            os.environ['PLACE_SHUT']='yes' if label=='behind the shutter' else 'no'
            os.environ.update(PLACE_INDEX=str(i),PLACE_GAP=str(gap),
                              PLACE_OWNER='yes' if owner else 'no',
                              PLACE_TURN='yes' if turn else 'no')
            row['observation']=p=read(h['play'](15,'main',first))
            row['misses']=check(p,gap,owner,turn)
            if label=='behind the shutter' and not p.get('switch',{}).get('shut'):
                row['misses'].append('camera closure not observed')
        except Exception as e:
            traceback.print_exc()
            row['misses']=['interrupted '+str(e)]
        (root/f'{n}.result.json').write_text(json.dumps(row,indent=2)+'\n')
        print(json.dumps(row),flush=True)


if __name__=='__main__':
    main(int(sys.argv[1]))
