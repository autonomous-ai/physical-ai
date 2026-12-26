"""what_is_it.py (core-loop-m2, 26 Dec, 12:55). Does the thinking's model see what is drawn, asked plainly? One question, no history, three pictures."""
import base64, os, stream_see as S
for f in os.environ["PICS"].split(","):
    u = "data:image/jpeg;base64," + base64.b64encode(open(f, "rb").read()).decode()
    for q in ("What is in front of you? One line.", "Is anything dangerous or new here? One line."): print(os.path.basename(f), "|", q, "|", " ".join(S.call([{"role": "user", "content": [{"type": "text", "text": q}, {"type": "image_url", "image_url": {"url": u}}]}]).split())[:200])
