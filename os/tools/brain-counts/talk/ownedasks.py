# how often one finished job or one due thing was asked to be said, and how it ended
import json,sys,re,collections,datetime
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
for run in sys.argv[1:]:
    asks=collections.defaultdict(list); why=collections.defaultdict(collections.Counter); said=collections.Counter()
    for l in open(run+'/bus.jsonl',errors='replace'):
        h=l[:110]
        if '"mind/decision"' in h or '"robot/outcome"' in h or '"act/turns"' in h or '"voice/line"' in h:
            e=json.loads(l); b=e['b']; t=e['t']
            if t=='mind/decision':
                c=b.get('cause_id') or ''
                m=re.match(r'(work-[0-9a-f]+-\d+-\d+|due-[0-9a-f]+-\d+-\d+)',c)
                if m: asks[m.group(1)].append(e['at']); why[m.group(1)]['said' if b.get('said') else str(b.get('quiet'))]+=1
    for k,v in asks.items():
        if len(v)>6: print(run,k,len(v),'decisions',H(v[0]),'to',H(v[-1]),dict(why[k]))
