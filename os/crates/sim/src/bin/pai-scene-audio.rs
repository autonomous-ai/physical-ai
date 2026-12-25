//! Play the same microphone PCM on mic1/audio through pai-sound, pai-hear and pai-stop.
//! Only the speech services are scripted. Time events on one host clock.
use pai_bus::{
    monotonic_us,
    sim_units::{TABLE_FILE, Table},
};
use pai_msgs::Audio;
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
    let table = Table::at(root.join(TABLE_FILE))?;
    for (pid, service) in
        env::args()
            .skip(3)
            .zip(["pai-sound.service", "pai-hear.service", "pai-speak.service"])
    {
        table.started(pid.parse().unwrap(), service, "pai")?;
    }
    let bus = clock.bus(&root)?;
    let mut microphone =
        bus.publisher_declared(Audio::TOPICS[0], &Audio::declaration(), "scene_mic")?;
    let spec: Value = serde_json::from_slice(&fs::read(dir.join("cases.json"))?)?;
    let case = &spec["cases"][0];
    let act = case["act"].as_str().unwrap_or("");
    let after_answer = case["mode"] == "waiting";
    let mut answering = false;

    let delay = case["delay_us"].as_u64().unwrap();
    let ask = fs::read(dir.join("ask.pcm"))?;
    let word = fs::read(dir.join("stop.pcm"))?;
    let ask_at = case["ask_us"].as_u64().unwrap() - ask.len() as u64 * 1_000_000 / 32_000;
    let topics = [
        "speaker/played",
        Audio::PLAY_TOPIC,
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
    let mut zero = None;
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
                if *topic == Audio::PLAY_TOPIC {
                    if let Ok((header, data)) = Audio::split(&msg.payload) {
                        let peak = data
                            .chunks_exact(2)
                            .map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs())
                            .max()
                            .unwrap_or_default();
                        if peak > 0 {
                            println!(
                                "{}",
                                json!({"us":time,"t":"speaker/output","seq":header.sequence,"peak":peak,"stamp":msg.header.at_us})
                            );
                        }
                    }
                    continue;
                }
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
        let now = Instant::now();
        if now < next {
            std::thread::sleep((next - now).min(Duration::from_millis(3)));
            continue;
        }
        let time = monotonic_us();
        let tick = clock.read()?.monotonic_us;
        if zero.is_none() {
            zero = fs::read_to_string(dir.join("scene-start"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok());
        }
        if order.is_none() && zero.is_some_and(|start| time >= start + ask_at) {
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
