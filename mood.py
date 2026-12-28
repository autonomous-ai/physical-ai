import base64, glob, json, os, sys
def rows(path):
    import gzip
    for text in (gzip.open if path.endswith("gz") else open)(path, "rt", errors="replace"):
        try: one = json.loads(text)
        except ValueError: continue
        head = one.get("header")
        if not head or head["topic"].split("/", 1)[-1] is None: continue
        if not any(head["topic"].endswith(t) for t in ("expression/state", "thought/step", "act/now", "act/progress", "expression/feel", "act/request")): continue
        try: body = json.loads(base64.b64decode(one["payload_b64"]))
        except (ValueError, KeyError): continue
        yield head["at_us"], one.get("recv_us"), head["topic"], body
for run in sys.argv[1:]:
    seen = 0
    for path in sorted(os.path.join(d, f) for d, _, fs in os.walk(run) for f in fs if f.startswith("rec.jsonl")):
        folder = os.path.dirname(path)
        logs = "".join(open(p, errors="replace").read() for p in glob.glob(folder + "/*.log")[:40])
        if "calm-ends-it-after-5s" not in logs: continue
        seen += 1
        verdict = [l for l in logs.splitlines() if "calm-ends-it" in l][:1]
        print("==", run, verdict)
        all_ = list(rows(path)); named = None; last = "unset"
        for at, recv, topic, body in all_:
            if topic.endswith("thought/step"):
                mood = str((body.get("answers") or {}).get("mood"))
                if mood.startswith("happy") and named is None: named = at
        zero = named or all_[0][0]
        ms = lambda t: None if t is None else round((t - zero) / 1000, 1) if t < 1 << 52 else "not yet"
        for at, recv, topic, body in all_:
            if not -3_000_000 < at - zero < 13_000_000: continue
            if topic.endswith("expression/state"):
                felt = (body.get("mood") or {}).get("felt") or {}
                now = (felt.get("kind"), felt.get("until_us"))
                if now != last:
                    print(f"  {ms(at):>9} state felt={felt.get('kind')} since={ms(felt.get('since_us'))} until={ms(felt.get('until_us'))}")
                    last = now
            elif topic.endswith("thought/step"):
                print(f"  {ms(at):>9} step mood={(body.get('answers') or {}).get('mood')}")
            elif topic.endswith("act/now"):
                print(f"  {ms(at):>9} act/now {json.dumps(body)[:160]}")
            else:
                print(f"  {ms(at):>9} {topic} {body.get('act') or body.get('name') or ''} {body.get('state') or body.get('stage') or ''} {body.get('feeling') or body.get('kind') or ''}")
    print("--", run, seen, "recording(s)")
