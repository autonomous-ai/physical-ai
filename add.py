f='crates/mind/src/looked.rs'; s=open(f).read().rstrip()
assert s.endswith('}'); open(f,'w').write(s[:-1]+open('../extra/kw.rs').read()+'}\n')
