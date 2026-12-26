// Local pipe to the counter only. Never subscribe to media or make a recording.
use pai_bus::{Bus, Subscriber};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
fn clocks(p: &PathBuf, index: usize) -> u64 {
    fs::read_to_string(p)
        .ok()
        .and_then(|s| s.split_whitespace().nth(index)?.parse().ok())
        .unwrap_or(0)
}
fn main() -> io::Result<()> {
    assert!(!std::io::IsTerminal::is_terminal(&io::stdout()));
    let root = PathBuf::from(env::args().nth(1).unwrap());
    let file = root.join("scene-clock");
    let wall = file.clone();
    let bus = Bus::new(root.join("bus"))?
        .clocks(move || clocks(&wall, 1), move || clocks(&file, 0))
        .boot_id(Some("pai-sim-scene"));
    let mut pending: Vec<_> = env::args().skip(2).collect();
    let mut ears: Vec<Subscriber> = Vec::new();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut next = Instant::now();
    loop {
        if Instant::now() >= next {
            next = Instant::now() + Duration::from_secs(1);
            pending.retain(|topic| match bus.subscribe(topic, "night_count") {
                Ok(sub) => {
                    ears.push(sub);
                    false
                }
                Err(_) => true,
            });
            for ear in &ears {
                writeln!(
                    out,
                    "S\t{}\t{}\t{}\t{}\t{}",
                    ear.topic(),
                    ear.repeated(),
                    ear.expired(),
                    ear.malformed(),
                    ear.declaration().is_some() as u8
                )?;
            }
        }
        for ear in &mut ears {
            let mut budget = 96;
            while let Some(m) = ear.recv_queued(&mut budget)? {
                let h = &m.header;
                write!(
                    out,
                    "M\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t",
                    h.topic,
                    h.source,
                    h.boot,
                    h.seq,
                    h.at_us,
                    h.at_unix_ms,
                    m.gap,
                    m.publisher_restarted as u8
                )?;
                if h.enc == pai_bus::JSON
                    && matches!(
                        h.topic.as_str(),
                        "hearing/line"
                            | "world/state"
                            | "call/verdict"
                            | "hearing/turn"
                            | "act/progress"
                            | "act/turns"
                            | "voice/line"
                            | "mind/decision"
                            | "schedule/due"
                            | "memory/today"
                            | "memory/week"
                            | "voice/state"
                            | "tasks/progress"
                    )
                {
                    for b in m.payload {
                        if b != b'\n' && b != b'\r' {
                            out.write_all(&[b])?;
                        }
                    }
                } else {
                    use std::hash::{DefaultHasher, Hasher};
                    let mut hash = DefaultHasher::new();
                    hash.write(&m.payload);
                    write!(out, "{}", hash.finish())?;
                }
                writeln!(out)?;
            }
        }
        out.flush()?;
        thread::sleep(Duration::from_millis(5));
    }
}
