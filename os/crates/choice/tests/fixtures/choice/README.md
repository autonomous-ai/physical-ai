Replay scenes for the choice (`tests/it/choice.rs`): one bus message a line,
`{"at_ms", "topic", "payload"}`, played on a fresh bus at its time from the
start. An impulse's `since_us` and `until_us` are counted from the start too.
The test says what each scene must decide.
