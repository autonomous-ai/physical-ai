# Who came between two visits?

Ana is at the lamp for a minute, goes, somebody is there for 5 or 20 s, and Ana is back. Is the one in the middle told as Ana? And is Ana, looking away herself, still Ana? The prints of real faces go through the eyes' own numbering (`bus_out::Ids`) and `pai-world`'s own code. Contract 0.504 was counted with it (#13006).

```sh
cd os
cargo build --release --manifest-path tools/brain-counts/who-came/Cargo.toml --target-dir FOLDER
python3 tools/brain-counts/who-came/between.py FOLDER/release/who-came LOOKS.json
```

`LOOKS.json` is not here: prints of faces are people's. It is a list of `[film, looks]`; a look is a list of faces `[_, [left, top, right, bottom] in shares, print]`, four looks a second, one film a person. `between.py` needs `numpy`.

It needs a `pai-eyes` with `Ids::unlike` (`world/monday`, or whatever has 0.504).
