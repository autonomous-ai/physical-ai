import tarfile,io,sys
src,out,name,ref=sys.argv[1:]; a=tarfile.open(src); o=tarfile.open(out,"w",format=tarfile.USTAR_FORMAT); n=0
for m in a:
    p=m.name.split("/")
    if len(p)<2 or p[0]!="skills" or "tests" in p[2:3] or not(m.isdir() or m.isreg()): continue
    if len(p)==2 and not m.isdir(): continue
    m.name="skills-"+name+"/"+"/".join(p[1:]); m.uid=m.gid=0; m.uname=m.gname="root"; m.mode=0o755 if m.isdir() else 0o644; m.pax_headers={}; n+=m.isreg()
    o.addfile(m,a.extractfile(m) if m.isreg() else None)
o.close()
old={t.name.split("/",1)[1]:tarfile.open(ref).extractfile(t).read() for t in tarfile.open(ref) if t.isreg() and "/" in t.name}
new={t.name.split("/",1)[1]:tarfile.open(out).extractfile(t).read() for t in tarfile.open(out) if t.isreg()}
old={k:v for k,v in old.items() if "/._" not in "/"+k}
print(name,"files",n,"skills",len({k.split("/")[0] for k in new}),"| against the ones on the lamp: only new",sorted(set(new)-set(old))[:5],"only old",sorted(set(old)-set(new))[:5],"changed",[k for k in new if k in old and new[k]!=old[k]])
