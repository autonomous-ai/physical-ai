"""How sure is pai-name with the arm moving as it is called, and with it still? moving.py RUN=SESSION... (cases.jsonl with the played times; body_joint_states and name_heard of the same time)"""
import sys,os,json,gzip,base64,collections
def rows(f):
    p=f if os.path.exists(f) else f+'.gz'
    if not os.path.exists(p): return
    for l in (gzip.open if p.endswith('gz') else open)(p,'rt'):
        try: r=json.loads(l); yield r['header'],json.loads(base64.b64decode(r['payload_b64']))
        except Exception: pass
O=[]
for a in [a for a in sys.argv[1:] if '=' in a]:
    run,s=(os.path.expanduser(x) for x in a.split('='))
    J=[(h['at_unix_ms'],b['position']) for h,b in rows(s+'/body_joint_states.jsonl')]
    N=[(b['hearing']/1000+h['at_unix_ms']-h['at_us']/1000,b['score']) for h,b in rows(s+'/name_heard.jsonl')]
    V=[(h['at_unix_ms'],b.get('answers') if not b.get('owed') and not b.get('silent') else None) for h,b in rows(s+'/voice_now.jsonl')]
    R=[(h['at_unix_ms'],b.get('reflex'),b.get('ask')) for h,b in rows(s+'/body_now.jsonl')]
    C=[json.loads(l) for l in open(run+'/cases.jsonl')]
    if os.path.exists(run+'/play.log'):  # the hour with steps: played times to the second, the sound some 2 s later: where the ear's own line begins
        import re,datetime
        L=sorted({b['start_us']/1000+h['at_unix_ms']-h['at_us']/1000 for h,b in rows(s+'/hearing_line.jsonl') if b.get('start_us')}); day=datetime.datetime.fromtimestamp(J[0][0]/1000).date(); C=[]
        for l in open(run+'/play.log'):
            m=re.match(r'(\d\d:\d\d:\d\d) +(\w+): (Hey Lamp.*)',l)
            if m:
                t=datetime.datetime.combine(day,datetime.time.fromisoformat(m[1])).timestamp()*1000; q=[u for u in L if t+700<=u<=t+4000]
                C.append({'id':m[1],'said':[{'words':m[3],'from':q[0] if q else t+2000,'voice':m[2] if q else m[2]+'?'}]})
    for c in C:
        for x in c['said']:
            w=(x.get('words') or '').lower()
            if not w.startswith('hey lamp') or not x.get('from'): continue
            f=x['from']
            if not(J and J[0][0]<f<J[-1][0]-3000): continue
            j=[p for t,p in J if f-100<=t<=f+800]
            if len(j)<4: continue
            deg=max(max(q)-min(q) for q in zip(*j))*57.3
            n=max([y for t,y in N if f-300<=t<=f+2600] or [0]); sp=[v for t,v in V if t<=f+400][-1:]
            O.append((c['id'],round(deg,1),round(n,2),bool(sp and sp[0]),x.get('voice'),x.get('gain') or x.get('far')))
if __name__=='__main__':
    print(len(O),'calls'); 
    for sp in(False,True):
        for nm,lo,hi in(('still, under 0.5 deg',-1,.5),('a little, 0.5 to 3',.5,3),('moving, over 3',3,999)):
            q=[o for o in O if o[3]==sp and lo<o[1]<=hi]; 
            if q: print('lamp speaks' if sp else 'lamp silent',nm,len(q),'heard',sum(o[2]>=.5 for o in q),'sure',sum(o[2]>=.9 for o in q),'middle',sorted(o[2] for o in q)[len(q)//2])
    if '-v' in sys.argv: print(*O,sep='\n')
