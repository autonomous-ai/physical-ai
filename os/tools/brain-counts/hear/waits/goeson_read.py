"""Reads a played goeson30: goeson_read.py RUN SESSION… Did the lamp begin while the caller went on, and how long did an answer wait for somebody else? Numbers only.
"""
import sys,os,json,gzip,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))+'/../night'); from nobody import rows
def main(run,sess):
    f=run.rstrip('/')+'/cases.jsonl'; C=[json.loads(l) for l in (open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt'))]; V=[];T=[];L=[];N=[]
    for s in sess:
        V+=[(h['at_unix_ms'],b) for h,b in rows(s+'/voice_state.jsonl')]; T+=[(h['at_unix_ms'],b) for h,b in rows(s+'/hearing_turn.jsonl')]; N+=[(h['at_unix_ms'],b['score']) for h,b in rows(s+'/name_heard.jsonl')]
        L+=[(b['start_us']/1000+h['at_unix_ms']-h['at_us']/1000,b) for h,b in rows(s+'/hearing_line.jsonl') if b.get('final')]
    V.sort(key=lambda x:x[0]); out=collections.defaultdict(list)
    for c in C:
        k=c['id'][3]; call=next(l for l in c['said'] if l['role']=='lamp'); behind=[l for l in c['said'] if l is not call and l['from']>call['to']]; b=behind[0]; z=c['z']
        name=max([y for t,y in N if call['from']-300<=t<=call['to']+1500] or [0]); told=any(x.get('state')=='goes_on' for t,x in T if b['from']<=t<=b['to']+1500)
        first=next((t for t,x in V if call['to']-200<=t<=z and x.get('state')=='speaking' and not x.get('remark')),None)
        over=first is not None and first<b['to']-300; ids={x.get('sound',{}).get('voice') for u,x in L if call['from']-800<=u<=b['to'] if x.get('sound')}
        out[k].append((c['id'],name>=.5,told,first and (first-call['to'])/1000,over,len(ids-{None})))
    for k in 'abcdo':
        q=out.get(k,[]); h=[x for x in q if x[1]]; t=sorted(x[3] for x in h if x[3])
        print(k,len(q),'cases, name heard',len(h),'| told as another\'s',sum(x[2] for x in h),'| began before they were through',sum(x[4] for x in h),'| call\'s end to first sound, middle',t and round(t[len(t)//2],1),'no answer',sum(x[3] is None for x in h))
    if '-v' in sys.argv: [print('  ',*x) for q in out.values() for x in q]
if __name__=='__main__': a=[x for x in sys.argv[1:] if x!='-v']; main(a[0],a[1:])
