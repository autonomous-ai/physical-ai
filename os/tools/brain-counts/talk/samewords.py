import json,sys,os,re,collections,datetime
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
tot=rep=quiet_between=0
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    ask={}; said=[]; heard=[]
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:100]
        if '"act/request"' in h:
            e=json.loads(l); b=e['b']
            if b.get('from')=='thought' and (b.get('action') or {}).get('kind')=='talk': ask[b.get('id')]=b['action'].get('what')
        elif '"mind/decision"' in h:
            e=json.loads(l); b=e['b']
            if b.get('cause_id') in ask:
                for s in b.get('says') or []: ask['say:'+str(s)]=1
                ask['dec:'+str(b.get('id'))]=1
        elif '"voice/line"' in h:
            e=json.loads(l); b=e['b']; d=re.sub(r'(-p\d+)?-s\d+$','',b.get('ask') or '')
            if ('dec:'+d) in ask or b.get('app')=='mind': 
                if (b.get('text') or '').strip(): said.append((e['at'],b['text'].strip(),b.get('cut')))
        elif '"hearing/line"' in h:
            e=json.loads(l); b=e['b']
            if b.get('final') and b.get('words'): heard.append((e['at'],b['words']))
    seen={}
    for at,t,c in said:
        tot+=1; k=re.sub(r'[^a-z0-9 ]','',t.lower())
        if k in seen and at-seen[k]<600000 and at-seen[k]>1500:
            rep+=1; n=[w for a,w in heard if seen[k]<a<at]; quiet_between+=not n
            print(run,H(seen[k]),'->',H(at),'| lines between',len(n),'|',t[:80])
        seen[k]=at
print('its own remarks said',tot,'word for word again',rep,'of them with no line in between',quiet_between)
