import sys,json,collections
import kinds as K
G={x['line']:x for x in json.load(open('again.json'))}
C=collections.defaultdict(lambda:[0,0]); d=collections.defaultdict(list)
for k,b,to in K.A:
    f=b[-1] if b else 'none'; t=K.truth(k); x=K.X.get(k) or {}; g=G.get(k) or {}; yes=to=='Lamp'
    if t=='not played': t='our own voice' if (g.get('over_own') or 0)>=.5 or (g.get('own_words') or 0)>=.7 else 'not played, not our voice'
    age='until 27 Dec evening (d1 e1 f1)' if (x.get('run') or '')[:2] in('d1','e1','f1') else 'since (g1 to j1)' if x.get('run') and x['run']!='hour-people' else 'other'
    kind='person' if f=='Person' else 'the four others' if f!='none' else 'none'
    for key in((kind,t,age),(kind,t,'all')): C[key][0]+=yes; C[key][1]+=1
    if f=='Person': anyo=[z for z in b if z in('Phone','Radio','Themselves','Pet')]; C[('person at last, another kind before' if anyo else 'person each time' if 'Lamp' not in b else 'person, the lamp before',t,'all')][0]+=yes; C[('person at last, another kind before' if anyo else 'person each time' if 'Lamp' not in b else 'person, the lamp before',t,'all')][1]+=1
    if yes and x.get('dB') is not None: d[t].append(x['dB'])
for k in sorted(C): print(' | '.join(k),'|',C[k][0],'of',C[k][1])
for t,v in d.items(): v.sort(); print('dB of those that turned,',t,v if len(v)<20 else (v[len(v)//4],v[len(v)//2],v[3*len(v)//4],len(v)))
