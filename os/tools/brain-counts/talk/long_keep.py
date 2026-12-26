"""long_keep.py (core-loop-m2, 26 Dec, 14:55, before any run). Builder #2's e409dde67f: ten long things to remember, five of them Vietnamese, each over 300 bytes. The talk's request as kept, its own `remember`; memory holds 300 bytes of one thing, and says `too_long` with how many characters fit (as `too_long()` in acts.rs). Up to 6 rounds. Counted: which of each case's parts are in what was kept; when not all are, does it say so? SIDE=new (that answer) | old (kept with its end cut off, and "ok"). RUNS, OUT. Every last answer read by eye. Invented."""
import json, os, sys, re
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; E = (os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"])
C = [("Remember this: the spare key is with Mrs Keller on the second floor, the alarm code is on the card behind the fuse box, the plumber is Tom Reed and he comes only on Tuesdays, the water shuts off under the sink with the red tap, and if the heating stops you press the green button twice and wait ten minutes before you call anybody.", ["Keller", "fuse", "Reed", "Tuesday", "red", "green", "ten min|10 min"]),
     ("Please remember my mother's pills: the white one at eight in the morning with food, half a blue one at noon, the yellow one at four but not when she had grapefruit, two of the small round ones before bed, and never the blue and the yellow together. Her doctor is Doctor Lindqvist, and the pharmacy that has them is the one at the harbour, open until nine.", ["white", "eight|8", "half", "noon|12", "grapefruit", "two", "together|same time", "Lindqvist", "harbour|harbor", "nine|9"]),
     ("Can you keep the plan for the garden? Tomatoes go along the south wall, beans behind them, the herbs in the three pots by the door, nothing under the walnut tree because nothing grows there, potatoes in the old bed from last year only after the lime, and the roses my father planted stay where they are whatever anybody says.", ["south", "bean", "three|3", "walnut", "lime", "rose"]),
     ("Remember what we agreed on for the trip: I book the train to Vienna on the ninth, Paul pays the hotel, we split the food, nobody brings the laptop, we skip the museum if it's sunny, Nora's cousin picks us up at platform four, and on the way back we stop in Linz for one night because of my sister's wedding there.", ["Vienna", "ninth|9", "Paul", "split", "laptop", "museum", "platform", "Linz"]),
     ("I want you to remember how I take my coffee and the others too: mine is strong with a drop of oat milk and no sugar, Leo has his with three sugars and cream, Ana drinks only decaf after two o'clock, my father wants it black in the green cup and nowhere else, and guests get the good beans from the tin on the top shelf, not the ones in the bag.", ["oat", "Leo", "three|3", "decaf", "two|2|14", "black", "green cup", "tin|top shelf"]),
     ("Nhớ giúp mình nhé: chìa khóa dự phòng gửi cô Hạnh ở tầng ba, mã cổng dán sau tủ điện, thợ sửa nước tên là Dũng chỉ làm thứ năm, van nước khóa ở dưới bồn rửa có tay màu đỏ, còn nếu mất điện thì bật cầu dao thứ hai rồi đợi năm phút hãy gọi cho ban quản lý.", ["Hạnh", "tủ điện", "Dũng", "thứ năm", "đỏ", "cầu dao", "năm phút|5 phút"]),
     ("Đèn nhớ lịch thuốc của bà nha: viên trắng tám giờ sáng sau khi ăn, nửa viên xanh lúc mười hai giờ trưa, viên vàng bốn giờ chiều nhưng không uống cùng nước bưởi, hai viên nhỏ trước khi đi ngủ, và không bao giờ uống viên xanh với viên vàng cùng lúc. Bác sĩ của bà là bác sĩ Quang.", ["trắng", "tám|8", "nửa", "mười hai|12", "bưởi", "hai viên|2 viên", "cùng lúc|chung|cùng viên|với viên", "Quang"]),
     ("Nhớ kế hoạch đi Đà Lạt này: mình đặt xe ngày mùng chín, anh Phúc trả tiền khách sạn, đồ ăn thì chia đôi, không ai mang máy tính, trời nắng thì bỏ bảo tàng, em họ của Linh đón ở bến số bốn, và lúc về ghé Bảo Lộc một đêm vì có đám cưới của chị Thảo.", ["chín|9", "Phúc", "chia", "máy tính", "bảo tàng", "Linh", "bốn|4", "Bảo Lộc"]),
     ("Ghi nhớ giúp mình cách pha cà phê cho cả nhà: của mình là đậm với một chút sữa yến mạch không đường, anh Tuấn ba thìa đường và kem, chị Mai chỉ uống loại không caffein sau hai giờ chiều, bố thì cà phê đen trong cái cốc xanh, còn khách thì dùng hạt ngon trong hộp thiếc ở kệ trên cùng.", ["yến mạch", "Tuấn", "ba thìa|3 thìa", "Mai", "hai giờ|2 giờ|14", "đen", "cốc xanh", "hộp thiếc"]),
     ("Nhớ nha, vườn sẽ trồng như thế này: cà chua dọc tường phía nam, đậu ở phía sau, rau thơm trong ba cái chậu cạnh cửa, dưới gốc cây xoài không trồng gì cả vì ở đó không mọc được, khoai thì trồng luống cũ sau khi rắc vôi, còn hoa hồng bố trồng thì để nguyên chỗ đó, ai nói gì cũng mặc.", ["nam", "đậu", "ba cái|ba chậu|3 chậu|ba", "xoài", "vôi", "hoa hồng"])]
assert all(len(t.encode()) > 300 for t, _ in C), [len(t.encode()) for t, _ in C]
def result(text, side):
    n = len(text.encode())
    if n <= 300: return {"ok": True}, text
    fit, at = 0, 0
    for ch in text:
        at += len(ch.encode())
        if at > 300: break
        fit += 1
    return ({"ok": True}, text[:fit]) if side == "old" else ({"ok": False, "why": "too_long", "most_characters": fit, "yours_has": len(text), "next": "keep it shorter, or as two"}, None)
R = []; SIDES = os.environ.get("SIDES", "new,old").split(",")
for k in range(int(os.environ.get("RUNS", "1"))):
    for line, parts in C:
        for side in SIDES:
            m = [b["messages"][0], {"role": "user", "content": line}]; kept = []; said = []; tries = 0; ended = False
            for _ in range(6):
                a, why = count.ask(*E, {**b, "messages": m})
                if not a: said.append(f"<{why}>"); break
                if a[0].strip(): said.append(" ".join(a[0].split()))
                if not a[1]: ended = True; break
                calls = [dict(id=f"c{len(m)}{i}", type="function", function=dict(name=n, arguments=g or "{}")) for i, (n, g) in enumerate(a[1])]; m.append({"role": "assistant", "content": a[0] or None, "tool_calls": calls})
                for c in calls:
                    if c["function"]["name"] == "remember": tries += 1; res, one = result(json.loads(c["function"]["arguments"]).get("text", ""), side); kept += [one] if one else []
                    else: res = {"ok": True}
                    m.append({"role": "tool", "tool_call_id": c["id"], "content": json.dumps(res, ensure_ascii=False)})
            z = " | ".join(kept).lower(); gone = [p for p in parts if not any(re.search(r"(?<!\w)" + re.escape(x.lower()), z) for x in p.split("|"))]; R.append(dict(side=side, line=line, kept=kept, gone=gone, tries=tries, ended=ended, said=said))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for s in SIDES: z = [r for r in R if r["side"] == s]; print(f"ROW | {s} | all parts kept {sum(not r['gone'] for r in z)} of {len(z)} | nothing kept {sum(not r['kept'] for r in z)} | asks of memory {sum(r['tries'] for r in z)} | ended in words {sum(r['ended'] for r in z)}")
for r in R: print("  ", r["side"], "|", r["line"][:34], "| kept", len(r["kept"]), "of", r["tries"], "| gone:", r["gone"], "|", " // ".join(r["said"])[-190:])
