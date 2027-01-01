#!/usr/bin/env python3
"""turned_took.py MARKS.tsv FOLDER LIST: did the last answer of a marked line take effect? From the journal: first settled verdict, whether the last answer came behind it, and the last settled verdict; from the bus: every settled verdict, and whether an answer to that line was said."""
import sys,json,gzip,os,re,csv,collections
mk,fo,r=sys.argv[1:4]; M={m['line']:m for m in csv.DictReader(open(mk),delimiter='\t') if m['list']==r}
o=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
J=collections.defaultdict(list);B=collections.defaultdict(list);S=set()
for l in o(f'{fo}/{r}.journal'):
    q=re.search(r'pai-call: line \S+-line-(\d+) (was said to: (\w+) \(|settled: (not )?called)',l)
    if q and q[1] in M: J[q[1]].append('Q'+q[3][0] if q[3] else ('sN' if q[4] else 'sY'))
for l in o(f'{fo}/{r}/bus.jsonl'):
    h=l[:120]
    if '"call/verdict"' in h or '"mind/decision"' in h or '"voice/line"' in h:
        x=json.loads(l);b=x['b']
        if 'call/verdict' in h and b.get('settled'): B[b['line'].split('-line-')[-1]].append('Y' if (b.get('called')or{}).get('open') else 'N')
        elif 'mind/decision' in h and b.get('said') and b.get('cause')=='line': S.add(str(b.get('cause_id')).split('-line-')[-1])
        elif 'voice/line' in h and b.get('by')=='lamp' and b.get('answers'): S.add(str(b['answers']).split('-line-')[-1])
for n,m in M.items():
    j=J[n]; lastq=max((i for i,x in enumerate(j) if x[0]=='Q'),default=-1); s=[i for i,x in enumerate(j) if x[0]=='s']
    late=bool(s) and s[0]<lastq
    print('\t'.join([r,n,m['answers'],m['a request to the lamp in it'],'late' if late else 'in time',' '.join(j),''.join(B[n]),'answered' if n in S else 'no answer']))
