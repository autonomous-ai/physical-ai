//! What the microphone loop's canceller costs on this machine, block by block, as today and with microphone 2's beat
//! (docs/steady-reference.md). It opens no device, makes no sound and writes nothing but its lines.
//!
//! ```text
//! beat_probe [SECONDS] [as-given|beat]      # as root on a lamp, for the priority; both ways one after the other
//! ```
//!
//! It works at the microphone's own pace, 10 ms a block, on sound it makes: noise that swells as words do, and a
//! microphone that jumps on the beat. On Linux it takes `pai-sound.service`'s scheduling, round robin at 20, and says
//! so if it isn't let. Beside a lamp that runs, for one that speaks costs most.
#![allow(clippy::print_stdout, clippy::print_stderr)]
use pai_audio::{
    CAPTURE_SAMPLES, CaptureBlock, EchoProcessor, RENDER_SAMPLES, Reference, RenderBlock,
};
use std::time::{Duration, Instant};

/// The scheduling of `pai-sound.service`.
#[cfg(target_os = "linux")]
fn as_the_microphones() -> bool {
    use thread_priority::{
        RealtimeThreadSchedulePolicy, ThreadPriority, ThreadSchedulePolicy,
        set_thread_priority_and_policy, thread_native_id,
    };
    let Ok(twenty) = 20u8.try_into() else {
        return false;
    };
    let round_robin = ThreadSchedulePolicy::Realtime(RealtimeThreadSchedulePolicy::RoundRobin);
    let twenty = ThreadPriority::Crossplatform(twenty);
    set_thread_priority_and_policy(thread_native_id(), twenty, round_robin).is_ok()
}
#[cfg(not(target_os = "linux"))]
fn as_the_microphones() -> bool {
    false
}

fn say(name: &str, mut us: Vec<f64>) {
    us.sort_by(f64::total_cmp);
    let at = |part: f64| us[((us.len() - 1) as f64 * part) as usize];
    println!(
        "  {name}, us: mean {:.0}, middle {:.0}, 99 % {:.0}, longest {:.0}",
        us.iter().sum::<f64>() / us.len() as f64,
        at(0.5),
        at(0.99),
        at(1.0)
    );
}

fn run(seconds: usize, reference: Reference) {
    let mut echo = EchoProcessor::with_reference(false, reference).with_over_voice();
    let mut seed = 7u32;
    let played: Vec<i16> = (0..(seconds + 1) * 24_000)
        .map(|frame| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let swell = (frame as f32 / 24_000.0 * 9.0).sin().max(0.05);
            (((seed >> 18) as f32 - 8_192.0) * swell) as i16
        })
        .collect();
    let heard = |sample: usize| {
        let t = sample as f64 / 16_000.0;
        let jumps = (t / 3.328).floor() % 6.0;
        let at = (t - 0.06 - 256.0 / 48_000.0 * jumps) * 24_000.0;
        if at < 0.0 { 0 } else { played[at as usize] / 2 }
    };
    let (mut work, mut woken) = (Vec::new(), Vec::new());
    let begins = Instant::now();
    for block in 0..seconds * 100 {
        let due = Duration::from_millis(10 * block as u64);
        if let Some(wait) = due.checked_sub(begins.elapsed()) {
            std::thread::sleep(wait);
        }
        woken.push(begins.elapsed().saturating_sub(due).as_secs_f64() * 1e6);
        let render: RenderBlock = std::array::from_fn(|n| played[block * RENDER_SAMPLES + n]);
        let capture: CaptureBlock = std::array::from_fn(|n| heard(block * CAPTURE_SAMPLES + n));
        let start = Instant::now();
        echo.render(&render).expect("rendered");
        echo.capture(&capture, 0).expect("captured");
        work.push(start.elapsed().as_secs_f64() * 1e6);
    }
    let over = work.iter().filter(|&&us| us > 10_000.0).count();
    let way = match reference {
        Reference::Steady => "with the beat",
        Reference::AsGiven => "as today",
    };
    println!("{way}: {} blocks of 10 ms, {over} took longer", work.len());
    say("the work", work);
    say("woken late", woken);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds = args.next().map_or(60, |s| s.parse().expect("seconds"));
    let only = args.next();
    if !as_the_microphones() {
        eprintln!("not at the microphone's priority: run it as root on Linux");
    }
    for (name, reference) in [
        ("as-given", Reference::AsGiven),
        ("beat", Reference::Steady),
    ] {
        if only.as_deref().is_none_or(|only| only == name) {
            run(seconds, reference);
        }
    }
}
