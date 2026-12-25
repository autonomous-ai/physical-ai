//! Play two synthetic utterances through the virtual lamp's microphone after echo
//! removal. pai-stop alone detects the sound. Like a scene's "say", deliver
//! the transcript at voice/heard, 600 ms after the last sample of "Stop.".
//! Log receipt on the host clock, as the scene clock advances in 200 ms jumps.
use pai_bus::{
    monotonic_us,
    sim_units::{TABLE_FILE, Table},
};
use pai_msgs::{Audio, Speech};
use pai_sim::scene::Clock;
use serde_json::{Value, json};
use std::{
    env, fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    let dir = PathBuf::from(env::args_os().nth(1).expect("scene folder"));
    let pid: u32 = env::args().nth(2).expect("pai-stop pid").parse().unwrap();
    let root = dir.join("bus").canonicalize()?;
    Table::at(root.join(TABLE_FILE))?.started(pid, "pai-stop.service", "pai")?;
    let clock = Clock::attach(&dir.join("scene-clock"))?;
    let zero = clock.read()?.monotonic_us;
    let bus = clock.bus(&root)?;
    let mut microphone =
        bus.publisher_declared(Audio::OVER_VOICE_TOPIC, &Audio::declaration(), "voice")?;
    let mut transcript =
        bus.publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")?;
    transcript.stamp_monotonic_clock();
    let mut transcript_at = None;
    let spec: Value = serde_json::from_slice(&fs::read(dir.join("cases.json"))?)?;
    let case = &spec["cases"][0];
    let act = case["act"].as_str().unwrap_or("");
    let after_answer = case["mode"] == "waiting";
    let mut answering = false;
    let words = case["transcript"].as_str().unwrap_or("Stop.");
    let delay = case["delay_us"].as_u64().unwrap();
    let ask = fs::read(dir.join("ask.pcm"))?;
    let word = fs::read(dir.join("stop.pcm"))?;
    let ask_at = case["ask_us"].as_u64().unwrap() - ask.len() as u64 * 1_000_000 / 32_000;
    let topics = [
        "voice/state",
        "voice/progress",
        "voice/line",
        "thought/step",
        "mind/talk",
        "act/ask",
        "voice/heard",
        "hearing/line",
        "hearing/turn",
        "act/now",
        "act/progress",
        "act/turns",
        "act/request",
        "light/show",
        "light/reached",
        "body/posture",
        "body/now",
        "body/joint_states",
        "gate/hold",
        "stop/heard",
        "call/verdict",
        "robot/outcome",
        "mind/decision",
    ];
    let mut readers: Vec<_> = topics
        .into_iter()
        .map(|t| bus.subscribe(t, "audio_test").map(|s| (t, s)))
        .collect::<io::Result<_>>()?;
    let mut order = None;
    let mut due = None;
    let mut started = false;
    let mut sequence = 0;
    let mut active: Option<(&str, &[u8], usize)> = None;
    let mut first = None;
    let mut next = Instant::now();
    loop {
        for (topic, sub) in &mut readers {
            while let Some(msg) = sub.recv(Duration::ZERO)? {
                let time = monotonic_us();
                let Ok(p) = msg.parse::<Value>() else {
                    continue;
                };
                println!(
                    "{}",
                    json!({"us":time,"t":topic,"seq":msg.header.seq,"stamp":msg.header.at_us,"p":p})
                );
                if after_answer && order.is_some() && *topic == "voice/state" {
                    if p["state"] == "speaking" {
                        answering = true;
                    } else if answering && p["state"] == "resting" && due.is_none() {
                        due = Some(time + delay);
                    }
                }
                if !after_answer
                    && order.is_some()
                    && due.is_none()
                    && ((act.is_empty() && *topic == "voice/state" && p["state"] == "speaking")
                        || (!act.is_empty()
                            && *topic == "act/progress"
                            && p["what"].as_str() == Some(act)
                            && p["status"] == "started"))
                {
                    due = Some(time + delay);
                }
            }
        }
        if transcript_at.is_some_and(|due| monotonic_us() >= due) {
            transcript_at = None;
            let line = Speech {
                text: words.to_owned(),
                finished: true,
                locale: Some("en_US".to_owned()),
                request: None,
            };
            let sent = monotonic_us();
            transcript.publish_json(clock.read()?.monotonic_us, &line)?;
            println!("{}", json!({"t":"transcript/sent", "us":sent}));
        }
        let now = Instant::now();
        if now < next {
            std::thread::sleep((next - now).min(Duration::from_millis(3)));
            continue;
        }
        let time = monotonic_us();
        let tick = clock.read()?.monotonic_us;
        if order.is_none() && tick >= zero + ask_at {
            order = Some(time);
            active = Some(("ask", &ask, 0));
        }
        if !started && due.is_some_and(|d| time >= d) {
            active = Some(("word", &word, 0));
            started = true;
        }
        let mut data = [0_u8; 640];
        if let Some((name, clip, i)) = active {
            let n = (clip.len() - i).min(data.len());
            data[..n].copy_from_slice(&clip[i..i + n]);
            if i == 0 {
                first = Some(time);
                println!(
                    "{}",
                    json!({"t":format!("{name}/start"),"us":time,"scene":tick,"samples":clip.len()/2})
                );
            }
            if i + n == clip.len() {
                println!(
                    "{}",
                    json!({"t":format!("{name}/end"),"us":time+n as u64*1_000_000/32_000,"scene":tick,"first":first})
                );
                if name == "word" {
                    // The last microphone block spans [time - 20 ms, time].
                    let end_us = time - 20_000 + n as u64 * 1_000_000 / 32_000;
                    transcript_at = Some(end_us + 600_000);
                }
                active = None;
            } else {
                active = Some((name, clip, i + n));
            }
        }
        let block = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence,
        };
        microphone.publish_bytes(time, Audio::ENCODING, &block.block(&data)?)?;
        sequence += 1;
        next += Duration::from_millis(20);
        if next < Instant::now() {
            println!(
                "{}",
                json!({"t":"input/late","us":time,"lag":next.elapsed().as_micros() as u64})
            );
            next = Instant::now() + Duration::from_millis(20);
        }
    }
}
