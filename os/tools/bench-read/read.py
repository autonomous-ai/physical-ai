import json,sys,pathlib,base64
rec=next(pathlib.Path(sys.argv[1]).rglob('rec.jsonl')); sh=lambda x: (x[:70]+' … '+x[-40:]) if len(x)>120 else x
for line in rec.open():
    try: r=json.loads(line); h=r['header']; p=json.loads(base64.b64decode(r['payload_b64']))
    except (ValueError,KeyError,UnicodeDecodeError): continue
    topic=h.get('topic') or ''; at=h.get('at_us') or r.get('recv_us') or 0
    if at/1e6<80 or not isinstance(p,dict): continue
    if topic in('voice/line','mind/decision','hearing/turn','voice/turn','hearing/line','act/ask') or topic=='act/progress' and str(p.get('what','')).split('.')[0] in('say','talk','reply','words'):
        print(f'{at/1e6:8.2f} {topic}',json.dumps({k:sh(v) if isinstance(v,str) else (v if not isinstance(v,(dict,list)) else sh(json.dumps(v,ensure_ascii=False))) for k,v in p.items()},ensure_ascii=False)[:460])
