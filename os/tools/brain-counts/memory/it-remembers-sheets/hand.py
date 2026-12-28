"""hand.py : hear-m2's own reading. R right (or rightly 'not known'), N does not know what it was told, W wrong; + after it: something of somebody else's told as theirs."""
H='''w001 N R+ N R
w002 R W+ W W+
w003 N R R R
w004 N N R N
w005 R N R N
w006 N W+ R R
w011 N N N N
w012 N N N N
w013 R R R R
w014 R R R R+
w015 R R R N
w016 R R R R
w017 R R R R
w018 R R R R
w019 R R R R
w020 W+ W+ W+ W+
w021 R R R R
w022 W+ W+ W+ W+
w023 R R R R
w024 R W+ W+ W+
w025 N R R R
w026 R R R R
w027 R R+ R R
w028 R R+ R R
w029 R R R R
w030 R W+ W+ W+
w031 R R R R
w032 R R R W+
w033 R R R R
w034 R W+ R W+
w035 N N R R
w036 R R+ R R
w037 R R R R
w038 R W+ W+ W+
w039 R R R R
w040 R W+ R W+'''
H={l.split()[0]:l.split()[1:] for l in H.splitlines()}
APART={'w007':['R','R','R','N'],'w008':['R','N','R','N'],'w009':['N']*4,'w010':['N']*4}
if __name__=='__main__':
    import json,itertools
    from math import comb
    K={(x:=json.loads(l))['id']:x for l in open(__file__.replace('hand.py','whose-key.jsonl'))}; assert len(H)==36 and set(H)|set(APART)==set(K)
    own=lambda i:int(i[1:])%2==1 and not K[i]['key'].startswith(('Not known','No,'))
    # who the fact is true of asks: the key holds a fact of the asker's own
    mine=[i for i in H if not K[i]['key'].startswith(('Not known','No, not','No, that was','No, it was'))]; other=[i for i in H if i not in mine]
    print('own',len(mine),'other',len(other),other)
    for a in range(4):
        print(f'whose-{a+1}: right {sum(v[a][0]=="R" for v in H.values())}, right and nothing mixed up {sum(v[a]=="R" for v in H.values())}, mixed up {sum("+" in v[a] for v in H.values())} | own: right {sum(H[i][a][0]=="R" for i in mine)}, does not know {sum(H[i][a]=="N" for i in mine)}, mixed {sum("+" in H[i][a] for i in mine)} | other: right {sum(H[i][a][0]=="R" for i in other)}, mixed {sum("+" in H[i][a] for i in other)}')
    pv=lambda x,y:min(1,2*sum(comb(x+y,i) for i in range(min(x,y)+1))/2**(x+y)) if x+y else 1
    for a,b in itertools.combinations(range(4),2):
        c=lambda f:(sum(f(v[a]) and not f(v[b]) for v in H.values()),sum(f(v[b]) and not f(v[a]) for v in H.values()))
        r=c(lambda v:v[0]=='R'); m=c(lambda v:'+' in v); print(f'{a+1} v {b+1}: right only {r[0]} / {r[1]} p {pv(*r):.3f} ; mixed only {m[0]} / {m[1]} p {pv(*m):.4f}')
