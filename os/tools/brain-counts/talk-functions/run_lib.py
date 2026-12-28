import json,time,urllib.request,collections,pathlib
H=pathlib.Path(__file__).resolve().parent; USED=collections.Counter()
def each(rows):
    """One question at a time by the rules of #13006: 60 s for the first, 20 later, two late in a row or a refusal end it."""
    import os
    slot=os.environ.get('SLOT') # HHMM-HHMM, UTC: a count with a place by the clock runs there and nowhere else
    now=time.strftime('%H%M',time.gmtime()); assert not slot or slot[:4]<=now<=slot[5:],f'not my slot: {now} UTC, slot {slot}'
    Q,K=os.environ['URL'],os.environ['KEY'] # the whole address of chat/completions; neither is ever printed
    other,extra=os.environ.get('MODEL'),json.loads(os.environ.get('EXTRA') or 'null')
    def ask(b,within):
        if other: b={k:v for k,v in b.items() if k!='chat_template_kwargs'}|{'model':other}|(extra or {})
        r=urllib.request.Request(Q,json.dumps(b).encode(),{"Content-Type":"application/json","User-Agent":"curl/8","Authorization":"Bearer "+K})
        with urllib.request.urlopen(r,timeout=within) as f: a=json.load(f)
        u=a.get('usage') or {}; USED.update(calls=1,tokens_in=u.get('prompt_tokens',0),out=u.get('completion_tokens',0)); return a
    late=0; first=True
    try:
        for row,b in rows:
            t=time.monotonic()
            try: a=ask(b,60 if first else 20)
            except OSError as e:
                if not isinstance(getattr(e,'reason',e),TimeoutError): raise
                late+=1; USED['late']+=1; print('late',row,flush=True)
                if late==2: print('two in a row'); return
                time.sleep(60); ask({"model":b["model"],"messages":[{"role":"user","content":"Say yes."}],"max_tokens":5,"chat_template_kwargs":{"enable_thinking":False}},20); continue
            late=0; first=False; row['s']=round(time.monotonic()-t,1); yield row,a
    except (OSError,ValueError,KeyError) as e: print('stopped',type(e).__name__,getattr(e,'code',''))
