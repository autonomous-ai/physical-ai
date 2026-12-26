"""Does memory keep what was really heard and said? Each line the talk answered (the words as read in the end, hearing/line; the lamp's words as spoken, voice/line) against memory's own entry of that minute.
usage (from the folder of the runs): python3 -B -I keptright.py ENTRIES.jsonl RUN… [-v]   (-v prints words: local only)"""
import json,re,sys,collections,difflib
args=[a for a in sys.argv[1:] if not a.startswith('-')]; V='-v' in sys.argv
norm=lambda s:' '.join(re.sub(r'[^a-z0-9]+',' ',re.sub(r'\[[^\]]*\]','',(s or '').lower()).replace("'",'').replace('’','')).split())
ENT=[json.loads(l) for l in open(args[0])]; ENT=[dict(person=r[0],id=r[1],kind=r[2],at=r[3],heard=r[4],said=r[5],text=r[6],active=r[7]) for r in ENT]
X=[e for e in ENT if e['kind']=='exchange']; used=set(); TOT=collections.Counter()
for run in args[1:]:
    H={};A=collections.defaultdict(list);D={};first={}
    for l in open(run+'/bus.jsonl'):
        h=l[:140]
        if '"hearing/line"' in h:
            r=json.loads(l); b=r['b']
            if b.get('words') is not None and (b.get('final') or b.get('again')): H[b['line']]=(r['at'],b.get('words'),b.get('again'))
            if b.get('words') and b['line'] not in first: first[b['line']]=b['words']
        elif '"voice/line"' in h:
            r=json.loads(l); b=r['b']
            if b.get('source')=='reply' and b.get('answers'): A[b['answers']].append((r['at'],b.get('text') or '',b.get('cut')))
    c=collections.Counter()
    for line,v in A.items():
        if line not in H: continue
        at,w,ag=H[line]; w=' '.join(x if isinstance(x,str) else x.get('word','') for x in w) if isinstance(w,list) else w
        c['answered lines']+=1
        near=[e for e in X if -30000<e['at']-at<240000]
        hit=[e for e in near if difflib.SequenceMatcher(None,norm(e['heard']),norm(w)).ratio()>.6]
        if not hit: c['no entry']+=1; V and print('   ',run,'NO ENTRY',w[:100]); continue
        e=min(hit,key=lambda e:abs(e['at']-at)+(0 if (e['person'],e['id']) not in used else 10**9)); used.add((e['person'],e['id']))
        c['kept']+=1; c['kept more than once']+=len([x for x in hit if norm(x['heard'])==norm(e['heard']) and abs(x['at']-e['at'])<12000])>1
        if norm(e['heard'])==norm(w): c['the words as read in the end']+=1
        else:
            c['other words kept']+=1; V and print('   ',run,'WORDS\n        read ',norm(w)[:120],'\n        kept ',norm(e['heard'])[:120])
        s=norm(' '.join(t for _,t,_ in sorted(v))); k=norm(e['said'])
        if s==k: c['its own words as spoken']+=1
        elif k.startswith(s) or s.startswith(k) or s in k or k in s: c['its own words, longer or shorter']+=1; V and print('   ',run,'SAID part\n        spoken',s[-90:],'\n        kept  ',k[-90:],[x for _,_,x in v][:2])
        else: c['its own words, others']+=1; V and print('   ',run,'SAID other\n        spoken',s[:120],'\n        kept  ',k[:120])
    TOT+=c; print(f'{run:16}',dict(c))
print('ALL',dict(TOT))
