# the whole lamp on the sixty: the thinking's own words, or the voice's to a line the judge takes (either look)
import json,re,sys,os
os.environ.setdefault("OPDIR","t9"); os.environ["SAVED"]="1"
R={r["name"]:r for r in json.load(open(sys.argv[1]))}; J={}
for l in open(sys.argv[2]):
    m=re.match(r"(.{8}) (\w\d\d) .*\| (\[.*)$",l)
    if m: J[m[2]]=m[3]
O={}
for l in open(sys.argv[3]):
    m=re.match(r"  (.{8}) (\w\d\d) \| .{0,70} \| (.*)$",l)
    if m:
        st=m[3].split(" || "); out=[]
        for s in st:
            v=re.findall(r"\[VOICE'S (.*?)\]",s); s2=re.sub(r"\[VOICE'S .*?\]","",s); n=s2.count("talk: "); out.append((n>len(v),bool(v)))
        O[m[2]]=(m[1].strip(),out)
import collections
C=collections.defaultdict(collections.Counter); W=collections.defaultdict(list)
for k,(right,o) in O.items():
    own=any(a for a,_ in o); left=any(b for _,b in o); j=J.get(k,""); v="lamp" in j
    c="its own" if own and not v else "both" if own and v else "voice (judge: lamp)" if v else "left to a voice that says nothing" if left else "silent"
    C[right][c]+=1; W[(right,c)].append(k)
for r in C: print(r,sum(C[r].values()),{c:(n,W[(r,c)]) for c,n in C[r].items()})
