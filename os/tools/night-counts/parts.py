# parts of the wait of every answer, from the journal and the voice's events: python3 parts.py JOURNAL.gz EVENTS.jsonl OFFSET FROM_UNIX
import gzip,json,re,sys,time,collections
J,EV,o,frm=sys.argv[1],sys.argv[2],float(sys.argv[3]),float(sys.argv[4])
day=time.strftime("%Y-%m-%d ",time.localtime(frm)); F=lambda s:time.strftime("%H:%M:%S",time.localtime(s))
def tm(x): return time.mktime(time.strptime(day+x[:8],"%Y-%m-%d %H:%M:%S"))+float("0"+x[8:])
yes={};words={};kept=set()
for l in gzip.open(J,"rt",errors="replace"):
    m=re.match(r"\S+ +\d+ (\d\d:\d\d:\d\d\.\d+) ",l)
    if not m or "pai-mind" not in l: continue
    if (g:=re.search(r"line (\S+) settled: called by (\w+)",l)): yes[g[1]]=(tm(m[1]),g[2])
    elif (g:=re.search(r"line (\S+): whole; first words (\d+) ms",l)): words[g[1]]=int(g[2])/1e3
    elif (g:=re.search(r"line (\S+): its talk was begun beside",l)): kept.add(g[1])
E=[]
for l in open(EV):
    try:e=json.loads(l)
    except ValueError: continue
    if e.get("at_us"): E.append((e["at_us"]/1e6+o,e))
end=[(t,e) for t,e in E if e["kind"]=="local_endpoint"]; snd=[t for t,e in E if e["kind"]=="speaker_first_write"]; adm=[(t,e) for t,e in E if e["kind"]=="input_admitted" and e.get("admission_basis")=="mind_talk"]
R=[]; Y=sorted((t,w,i) for i,(t,w) in yes.items() if t>=frm and i in words)
for n,(t,w,i) in enumerate(Y):
    c=[x for x in end if t-9<x[0]<t+.3]
    if not c: continue
    nxt=Y[n+1][0] if n+1<len(Y) else t+30; fw=t+words[i]; s=[x for x in snd if fw-.05<=x<min(nxt,fw+12)]
    if not s: continue
    q=c[-1][1].get("includes_silence_wait_ms",0)/1e3; a=[x for x,_ in adm if fw-.1<=x<=s[0]+.05]
    R.append(dict(line=i,why=w,at=t,kept=i in kept,wait=q,yes=max(0,t-c[-1][0]),words=words[i],taken=a[0]-fw if a else None,sound=s[0]-fw,all=q+max(0,t-c[-1][0])+words[i]+s[0]-fw))
def q2(v): v=sorted(x for x in v if x is not None); return "%.1f / %.1f"%(v[len(v)//2],v[min(len(v)-1,int(.9*len(v)))]) if v else "-"
print("answers with first words",len(Y),"matched",len(R))
for n,X in [("all",R)]+[(k,[r for r in R if r["why"]==k]) for k in sorted({r["why"] for r in R})]+[("begun early",[r for r in R if r["kept"]])]:
    print("%-12s %3d"%(n,len(X)),{k:q2([r[k] for r in X]) for k in("wait","yes","words","taken","sound","all")},"within 3 s",sum(r["all"]<=3 for r in X))
if "-v" in sys.argv:
    for r in R: print(F(r["at"]),r["why"],r["line"][-7:],"kept" if r["kept"] else "",*("%s %.1f"%(k,r[k]) for k in("wait","yes","words","taken","sound","all") if r[k] is not None))
if "--json" in sys.argv: json.dump(R,open("parts.json","w"))
