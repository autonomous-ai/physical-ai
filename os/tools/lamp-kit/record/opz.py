import builtins,gzip,os
_o=builtins.open
def open_(p,*a,**k):
    "a recording's file, or its packed one when only that is there"
    if isinstance(p,(str,os.PathLike)) and not os.path.exists(p) and os.path.exists(str(p)+".gz") and (not a or a[0] in("r","rt","rb")): return gzip.open(str(p)+".gz",(a[0] if a and a[0]=="rb" else "rt"),**k)
    return _o(p,*a,**k)
builtins.open=open_
