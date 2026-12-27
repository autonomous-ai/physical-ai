# needless speech and wished-for speech by step, over the saved rounds of each side
import json,os,sys,glob,re
os.environ["SAVED"]="1"; os.environ.setdefault("OPDIR","u5"); sys.path.insert(0,sys.argv[1]); os.chdir(sys.argv[1])
import sixty
W={r["id"]:r["right"]["does"]=="speaks" for r in sixty.L}; T=sys.argv[2]
for side in sys.argv[3:]:
    out={True:[],False:[]}
    for f in sorted(glob.glob(f"{T}/s6_{side}_*.json")):
        R=json.load(open(f)); n={}
        for want in (True,False):
            x=[r for r in R if "failed" not in r and W[r["name"]]==want]; sp=[[bool(sixty.speaks(s)) for s in r["steps"]] for r in x]
            out[want].append([sum(s[k] for s in sp if len(s)>k) for k in range(3)]+[sum(any(s) for s in sp)])
    print(side, "| should not, steps 1,2,3,any per round:", out[False], "sum", [sum(c) for c in zip(*out[False])], "| should:", [sum(c) for c in zip(*out[True])], "rounds", len(out[True]))
