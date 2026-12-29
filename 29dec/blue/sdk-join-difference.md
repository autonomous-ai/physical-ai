# The eight SDK files: what differs between `5f2e930f7b` (read) and `edf5684504` (joined)

This compares what the deletion does to each file, not the files themselves: its change over `8a9fa58543` against its change over `7de9657a9b`. `<` stands only in the read one, `>` only in the joined one.

**In short**
- Base: a line may now be asked in another voice, and the answer says it was said in the usual one. The join keeps that answer and its test, and takes out the words on the old voice and the one check that a voice asked for reached the old voice's own socket.
- `offered.rs`: the base's list has one name more, `hearing/its_name`. It stays, not offered to programs.
- `looked_within.txt`: three nested fields more in the row `world/state`: `here.last_heard_us`, `self.last[].heard`, `self.passed[].heard`.
- `topics.md` and the two `catalog.json` are made by `gen.py`: `python3.12 -B sdk/reference/gen.py --check` says every page is current.

**By hand, line by line**

```diff
### sdk/bridge/src/offered.rs
32c32
< -pub const NOT_OFFERED: [&str; 17] = [
---
> -pub const NOT_OFFERED: [&str; 18] = [
### sdk/bridge/tests/bridge.rs
233a234,235
> +        }
> +    }
264d265
< +        }
266d266
< +    }
288a289,290
> -    // The old voice's socket named by a program itself.
> +    // A line a program gives `robot/socket` itself goes the same way.
342a345,353
> -    // Another voice is the old voice's to take: passed on as asked, its answer as it gives it.
> -    assert_eq!(
> -        client
> -            .call("voice/say", json!({"text": "Hi", "voice": "Rachel"}))
> -            .await,
> -        Ok(json!({"outcome": "spoken"}))
> -    );
> -    let line: Value = serde_json::from_str(&said.recv_timeout(WAIT).unwrap()).unwrap();
> -    assert_eq!(line["voice"], json!("Rachel"));
### sdk/reference/gen.py
14a15
> -            ("voice", "string", "With exact words: one of the lamp's voices for this line alone, such as Rachel; the voice in use stays. Empty is the voice in use; the old voice refuses another name. Through `pai-act` the line is said in the usual voice, and the answer of a line said, whole or in part, has `voice`: `usual` and `asked`: what you asked."),
15a17
> +            ("voice", "string", "A line cannot be asked in another of the lamp's voices: it is said in the usual one, and the answer of a line said, whole or in part, has `voice`: `usual` and `asked`: what you asked. Empty, or none, is the voice in use."),
### sdk/reference/services.md
9a10
> -| `voice` | string | With exact words: one of the lamp's voices for this line alone, such as Rachel; the voice in use stays. Empty is the voice in use; the old voice refuses another name. Through `pai-act` the line is said in the usual voice, and the answer of a line said, whole or in part, has `voice`: `usual` and `asked`: what you asked. |
10a12
> +| `voice` | string | A line cannot be asked in another of the lamp's voices: it is said in the usual one, and the answer of a line said, whole or in part, has `voice`: `usual` and `asked`: what you asked. Empty, or none, is the voice in use. |
```

**To see it yourself**

```bash
git fetch origin blue/monday-tenth blue/deletion-over-29th-morning
for f in sdk/bridge/src/offered.rs sdk/bridge/tests/bridge.rs sdk/bridge/tests/looked_within.txt sdk/js/src/catalog.json sdk/python/src/pai/catalog.json sdk/reference/gen.py sdk/reference/services.md sdk/reference/topics.md; do
  echo "## $f"
  diff <(git diff -U0 8a9fa58543 5f2e930f7b -- $f | grep '^[-+]') \
       <(git diff -U0 7de9657a9b edf5684504 -- $f | grep '^[-+]')
done
```
