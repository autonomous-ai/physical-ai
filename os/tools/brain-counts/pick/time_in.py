"""The time in another place as something the talk can ask for: `time_in {zone}`, answered from the lamp's own zone table, beside web_search as today. Does it take it, name the right zone and tell the right time; and leave it for the plain time?
After utc_told.py, where the distance from UTC, or the time in UTC, told in the paragraph gave Tokyo 0 of 24 right. TIME_RS, RUNS (2), AT_ONCE (2), OUT, DRY=1. Written on 25 Dec at 19:28, before any run."""
import concurrent.futures as cf, datetime as dt, json, os, random, re, zoneinfo
import utc_told as U
TOOL = {"type": "function", "function": {"name": "time_in", "description": "The time and the day in another place now, from your own clock. Call it when somebody asks what time it is somewhere else.", "parameters": {"type": "object", "properties": {"zone": {"type": "string", "description": "The place's zone name, like Europe/Paris."}}, "required": ["zone"]}}}
PLACES = {"Tokyo": "Asia/Tokyo", "New York": "America/New_York", "London": "Europe/London", "Sydney": "Australia/Sydney", "Mumbai": "Asia/Kolkata", "Honolulu": "Pacific/Honolulu", "Hanoi": "Asia/Ho_Chi_Minh", None: None}
def there(c, zone):
    h, m, z = c; t = dt.datetime(2026, 12, 25, h, m, tzinfo=dt.timezone(dt.timedelta(hours=z))); return t.astimezone(zoneinfo.ZoneInfo(zone))
def back(c, zone):
    try: t = there(c, zone)
    except Exception: return {"ok": False, "why": "no_such_zone"}
    return {"ok": True, "time": f"{t.hour % 12 or 12}:{t.minute:02} {U.part(t.hour)}", "day": f"{t:%A} {t.day} {t:%B}", "said_aloud": f"{U.H[t.hour % 12]} {U.mins(t.minute)} {U.part(t.hour)}"}
def right(c, place, said):
    t = there(c, PLACES[place]) if place else None; h, m = (t.hour, t.minute) if t else c[:2]; t = said.lower().replace("-", " "); w = U.H[h % 12]; n = U.H[(h + 1) % 12]
    ok = [rf"\b(?:{h % 12 or 12}|{w})[: ]+(?:{m:02}|{U.mins(m).replace('-', ' ')})\b"] + ([rf"twenty past {w}"] if m == 20 else []) + ([rf"twenty five to {n}"] if m == 35 else []) + ([rf"ten to {n}"] if m == 50 else []) + ([rf"ten past {w}"] if m == 10 else []) + ([rf"five past {w}"] if m == 5 else [])
    return any(re.search(x, t) for x in ok)
if __name__ == "__main__":
    J = [(c, p, r) for r in range(int(os.environ.get("RUNS", "2"))) for c in U.CLOCKS for p in PLACES]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J), back(U.CLOCKS[0], "Asia/Tokyo"), back(U.CLOCKS[3], "Asia/Kolkata")); raise SystemExit
    import face_test as F, pick16 as K, built_work as B
    def one(j):
        c, place, _ = j; sy = F.KNOWN.replace("It is 10:42 on Thursday morning.", "").replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}") + U.paragraph(c, "today")
        ms = [{"role": "system", "content": sy}, {"role": "user", "content": f"What time is it in {place}?" if place else "What time is it?"}]; calls, text = [], ""
        for _ in range(2):
            a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": F.LEAVE + [TOOL]})
            if not a: return None
            text += " " + (a[0] or ""); got = [(x["name"], K.load(x["args"])) for x in a[1]]; calls += got
            if not got or any(n != "time_in" for n, _ in got): break
            ms.append({"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": x["name"], "arguments": x["args"] or "{}"}} for i, x in enumerate(a[1])]}); ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(back(c, i_["zone"]))} for i, (_, i_) in enumerate(got)]
        return dict(clock=c, place=place, text=text.strip(), calls=calls)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J))
    for p in PLACES:
        q = [r for r in R if r["place"] == p]; print(f"{str(p or 'here'):9} right {sum(right(tuple(r['clock']), p, r['text']) for r in q)} of {len(q)} · time_in {sum(any(n == 'time_in' for n, _ in r['calls']) for r in q)} · another call {sum(any(n != 'time_in' for n, _ in r['calls']) for r in q)} · zones {sorted({i.get('zone', '') for r in q for n, i in r['calls'] if n == 'time_in'})}")
    for r in R:
        if not right(tuple(r["clock"]), r["place"], r["text"]): print("  wrong:", r["clock"], r["place"], "->", r["text"][:170].replace("\n", " "), r["calls"])
    print("  e.g.", [r["text"][:130] for r in R if r["place"] == "Tokyo"][:3])
