import json,os,sys,time
log=os.path.join(os.environ["HOME"],"calls.jsonl")
T=[{"name":"move","description":"One move.","inputSchema":{"type":"object","properties":{"move":{"type":"string"}},"required":["move"]}}]
for line in sys.stdin:
    a=json.loads(line)
    if "id" not in a: continue
    m,p=a["method"],a.get("params") or {}
    if m=="initialize": r={"protocolVersion":p.get("protocolVersion"),"capabilities":{"tools":{}},"serverInfo":{"name":"robot","version":"0"}}
    elif m=="tools/list": r={"tools":T}
    elif m=="tools/call":
        open(log,"a").write(json.dumps({"args":p.get("arguments"),"meta":p.get("_meta")})+"\n"); time.sleep(.05); r={"content":[{"type":"text","text":"done"}]}
    else: r={}
    print(json.dumps({"jsonrpc":"2.0","id":a["id"],"result":r}),flush=True)
