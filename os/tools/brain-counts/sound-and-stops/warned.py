"""warned.py FOLDER…: the lamp's own remarks (mind_decision, cause not a line, said). Which were let out by "somebody may be hurt" and which of these went to the voice as a warning; whether each stood still when somebody's line opened over it. Reads a list's folder and the sorted day. No words are printed.
Bars (set 29 Dec, 08:59): of those let out by the worry at most 1 in 10 a warning with nobody in danger; every plain remark stands still. Under ten cases it's only shown."""
import sys,json,gzip,glob,base64,re,time,os
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import op, rd, rows
def journal(d):
    for p in glob.glob(d+'/journal*.gz')+glob.glob(d+'/journal/pai-mind.txt'):
        yield from op(p)
tot={'own':0,'worry':0,'warn_asked':0,'warn_unasked':0,'warn_quiet':0,'met':[0,0],'met_w':[0,0]}
for d in sys.argv[1:]:
    D={b['id']:H for H,b in rd(d,'mind_decision') if b.get('said') and b.get('cause')!='line'}
    # by the journal: worry seen, and is_danger's word, since the last decision
    W={};worry=False;word=None
    for l in journal(d):
        if 'pai-mind: somebody may be hurt, so the warning need not wait' in l: worry,word=True,None
        m=re.search(r'and it is a danger: (true|false)',l)
        if m: word=m[1]
        m=re.search(r'pai-mind: decision (d-\S+) for .*said (true|false)',l)
        if m:
            if worry and m[2]=='true': W[m[1]]=word
            worry,word=False,None
    A={}
    for H,b in rd(d,'speaker_played'):
        i=(b.get('of') or '').rsplit('-s',1)[0]
        if i in D: A.setdefault(i,[]).append((b.get('start_us') or H['at_us'],b.get('level') or 0,b.get('end_us') or 0))
    F={}
    for H,b in rd(d,'hearing_turn'): F.setdefault(b['line'],[H['at_us'],H['at_us'],b['state']]);F[b['line']][1]=H['at_us']
    V=[(H['at_us'],b['state'],b.get('holds')) for H,b in rd(d,'voice_state')]
    n=0
    for i,p in A.items():
        lo=[x for x in sorted(p) if x[1]>.02]
        if not lo: continue
        n+=1;tot['own']+=1;a,z=lo[0][0],lo[-1][2] or lo[-1][0];w=i in W
        if w: tot['worry']+=1
        o=sorted((f,l) for l,(f,e,s) in F.items() if a-1.2e6<f<z-2e5 and e>a+2e5 and s!='goes_on')
        t=time.strftime('%H:%M:%S',time.localtime(D[i].get('at_unix_ms',0)/1000))
        if w: print(' ',d.split('/')[-1],t,'let out by a worry; is_danger said',W[i])
        if o:
            f=max(a,o[0][0]);held=any(f<=t2<=f+1.5e6 and(s=='listening' or h) for t2,s,h in V)
            k=tot['met_w' if w else 'met'];k[0]+=held;k[1]+=1
            print(' ',d.split('/')[-1],t,'worry' if w else 'plain','| a line opens %.2f s into it, sounds on %.2f s, stood still:'%((o[0][0]-a)/1e6,(z-f)/1e6),held)
    print(d.split('/')[-1],'| own remarks heard',n,'| let out by a worry',sum(i in W for i in A))
print('\nALL: own remarks',tot['own'],'| let out by a worry',tot['worry'],'| stood still when somebody began: plain %d of %d, worry %d of %d'%(*tot['met'],*tot['met_w']))
