#!/usr/bin/env python3
"""pai-name for the lamp, that ONE file out of GitHub's package, by byte ranges: some 8 MB instead of 270. Its sum is checked before it's written.

    python3 get-pai-name.py              by the file PROGRAM beside this: the run's number, the sum, and the size of what is fetched
    python3 get-pai-name.py RUN SUM      any other

It wants gh, signed in (gh auth status). On a computer, not on the lamp. It lays the file beside itself."""
import sys,io,os,json,subprocess,urllib.request,urllib.error,zipfile,hashlib
HERE=os.path.dirname(os.path.abspath(__file__))
if len(sys.argv)==3: RUN,WANT=sys.argv[1:3]
elif len(sys.argv)==1 and os.path.exists(os.path.join(HERE,"PROGRAM")): RUN,WANT=open(os.path.join(HERE,"PROGRAM")).read().split()[:2]
else: raise SystemExit(__doc__)
R="repos/autonomous-ai/physical-ai/actions/"
gh=lambda *a: subprocess.check_output(["gh",*a],text=True).strip()
arts=json.loads(gh("api",R+f"runs/{RUN}/artifacts"))["artifacts"]
art=next(a for a in arts if __import__("re").fullmatch("lampos-arm64-[0-9a-f]{40}",a["name"]))
class Stop(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*a): return None
q=urllib.request.Request("https://api.github.com/"+R+f"artifacts/{art['id']}/zip",headers={"Authorization":"Bearer "+gh("auth","token")})
try: urllib.request.build_opener(Stop).open(q); raise SystemExit("no redirect")
except urllib.error.HTTPError as e: url=e.headers["Location"]
got=0
class Far(io.RawIOBase):
    def __init__(s):
        r=urllib.request.urlopen(urllib.request.Request(url,headers={"Range":"bytes=0-0"}))
        assert r.status==206,"no ranges"
        s.n=int(r.headers["Content-Range"].split("/")[1]); s.p=0
    def seekable(s): return True
    def readable(s): return True
    def tell(s): return s.p
    def seek(s,o,w=0): s.p=o+(0,s.p,s.n)[w]; return s.p
    def readinto(s,b):
        global got
        if s.p>=s.n or not len(b): return 0
        e=min(s.n,s.p+len(b))-1
        d=urllib.request.urlopen(urllib.request.Request(url,headers={"Range":f"bytes={s.p}-{e}"})).read()
        b[:len(d)]=d; s.p+=len(d); got+=len(d); return len(d)
z=zipfile.ZipFile(io.BufferedReader(Far(),1<<20))
m=[i for i in z.infolist() if i.filename.split("/")[-1]=="pai-name"]
if not m: raise SystemExit("not in it by itself: "+", ".join(f"{i.filename} {i.file_size}" for i in z.infolist()[:20]))
d=z.read(m[0]); s=hashlib.sha256(d).hexdigest()
if s!=WANT: raise SystemExit("wrong sum "+s+": nothing laid")
to=os.path.join(HERE,"pai-name"); open(to+".new","wb").write(d); os.chmod(to+".new",0o755); os.replace(to+".new",to); print("pai-name",len(d),"bytes, sum right, fetched",got)
