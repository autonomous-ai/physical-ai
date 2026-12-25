"""One tool, `look`, that answers with a small picture, as contract 0.188 has it: for picture.py."""
import base64, json, struct, sys, zlib

W, H = 320, 240
RAW = b"".join(b"\0" + bytes((x * 255 // W, y * 255 // H, 90)[c] for x in range(W) for c in range(3)) for y in range(H))
part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
PNG = b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(RAW)) + part(b"IEND", b"")
TOOL = {"name": "look", "description": "Turn your head there and see.", "inputSchema": {"type": "object", "properties": {"at": {"type": "string"}}, "required": ["at"]}}
for line in sys.stdin:
    asked = json.loads(line)
    if "id" not in asked:
        continue
    method, told = asked["method"], asked.get("params") or {}
    result = {"initialize": {"protocolVersion": told.get("protocolVersion"), "capabilities": {"tools": {}}, "serverInfo": {"name": "robot", "version": "0"}}, "tools/list": {"tools": [TOOL]},
              "tools/call": {"content": [{"type": "text", "text": "done"}, {"type": "image", "mimeType": "image/png", "data": base64.b64encode(PNG).decode()}]}}.get(method, {})
    print(json.dumps({"jsonrpc": "2.0", "id": asked["id"], "result": result}), flush=True)
