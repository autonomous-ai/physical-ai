#!/usr/bin/env python3
"""unheard_moments.py SHEET SAID ZERO_MS RUN: which moments of a sheet fall into lines the lamp has no words of (a reader failed), and how many of the film's words it has in each. Numbers only."""
import sys,json,re
sh,sd,z,run=sys.argv[1:5]; z=float(z)
T=lambda p:[l.rstrip('\n').split('\t') for l in open(p)]
W=lambda t:[w for w in re.findall(r"[a-z']+",t.lower()) if len(w)>1]
said=[(float(r[0]),float(r[1]),r[3]) for r in T(sd) if r[0][:1].isdigit()]
L={}
for l in open(run+'/bus.jsonl'):
    x=json.loads(l)
    if x['t']!='hearing/line': continue
    b=x['b']; s=(x['at']-z)/1e3; y=L.setdefault(b['line'],dict(a=s,w='',u=False,ms=0)); y['z']=s; y['w']=b.get('words') or y['w']; y['u']=bool(b.get('words_unknown')); y['ms']=max(y['ms'],(b.get('sound')or{}).get('for_ms')or 0)
bad=[(y['a']-1,max(y['a']+y['ms']/1e3,y['a']+.5)) for y in L.values() if y['u'] and not y['w'].strip()]
print('lines without words',[('%d:%02d'%divmod(int(a),60),round(b-a,1)) for a,b in bad])
H=T(sh); h=H[0]; n=0;tot=0;half=0;out=[]
for r in H[1:]:
    m=dict(zip(h,r)); a,b=float(m['from_s']),float(m['to_s'])
    if m['by']=='seen': continue
    f=[w for p,q,t in said if p<b and q>a for w in W(t)]
    have=' '.join(y['w'] for y in L.values() if y['a']-3<b and y.get('z',0)>a); h1=W(have); k=0; c={}
    for w in h1: c[w]=c.get(w,0)+1
    for w in f:
        if c.get(w,0): c[w]-=1; k+=1
    u=any(p<b and q>a for p,q in bad); tot+=1; half+=bool(f) and k*2>=len(f)
    if u: out.append(m['nr']+('t' if m.get('kind')=='talk' else ''))
    print(m['nr'],m.get('kind',''),'%d of %d words'%(k,len(f)),'UNHEARD LINE' if u else '')
print('moments with something to hear',tot,'| half the words there',half,'| touched by a line without words',out)
