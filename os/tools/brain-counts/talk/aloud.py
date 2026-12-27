"""Answers that are the model's own thinking, said aloud: how many, and for how long the voice went on. python3 -B aloud.py RUN... [-v]  (packed runs through z.py)"""
import json,sys,os,re,collections,datetime
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
v='-v' in sys.argv
T=re.compile(r"^(okay, |ok, |so, |hmm,? )?(the (user|person) (is|has|was|wants|asked|says|said|just|might|may|seems)|let me (check|look at|think about|see what) (the|what|work|if|whether)|looking at the (context|conversation|world|state)|i need to (check|figure|respond|answer|call|decide)|we need to|i should (respond|answer|call|check|say|keep))",re.I)
n=bad=0; S=[]
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    end={}; L=[]
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:100]
        if '"voice/line"' in h:
            e=json.loads(l); b=e['b']
            if b.get('text'): L.append((e['at'],b.get('ask'),b['text'],b.get('cut')))
        elif '"act/progress"' in h and '"speech"' in l[:600]:
            e=json.loads(l); b=e['b']
            if b.get('status') in('done','stopped'): end[b.get('id')]=(b.get('took_ms'),b.get('heard'))
    for at,k,t,c in L:
        n+=1
        if T.search(t.strip()):
            bad+=1; S.append(end.get(k,(None,None))[0] or 0)
            if v: print(run,H(at),'took',end.get(k),'cut',c,'|',t[:90].replace('\n',' '))
print('answers and lines',n,'its thinking aloud',bad,'seconds',[round(x/1000) for x in S])
