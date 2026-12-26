//! Films the ring `pai-light --draws` draws, beside a running lamp with no ring of its own:
//!
//!     ring_film BUS_ROOT FILE
//!
//! The same drawing, with a file in the device's place. FILE gets a line for each frame, for each stretch of voice that
//! sounded and for each word of the voice's state, all on one clock in microseconds, until this program is stopped.
//! `os/tools/light-lift/ring_follows.py` counts them.
use pai_bus::Bus;
use pai_ipc::monotonic_us;
use pai_light::ring::{Awake, Hears, Told};
use pai_msgs::{SpeakerPlayed, VoiceState};
use pai_ring::{EncodedFrame, FrameSink};
use pai_ring_loop::ring_light::RingLight;
use pai_ring_loop::ring_worker::{Senses, run_with_sink_senses};
use std::fs::File;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

struct Film(Arc<File>);

/// In one write, as three threads write here.
fn line(film: &File, text: &str) -> io::Result<()> {
    let mut film = film;
    film.write_all(format!("{text}\n").as_bytes())
}

impl FrameSink for Film {
    fn write_frame(&mut self, frame: &EncodedFrame) -> io::Result<()> {
        line(
            &self.0,
            &format!("frame\t{}\t{}", monotonic_us(), frame.peak()),
        )
    }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(root), Some(file)) = (args.next(), args.next()) else {
        return Err(io::Error::other("usage: ring_film BUS_ROOT FILE"));
    };
    let bus = Bus::new(&root)?;
    let film = Arc::new(File::create(file)?);
    let (says, sounds) = (Arc::clone(&film), Arc::clone(&film));
    let mut voice = bus.subscribe_typed(VoiceState::TOPIC, "ring_film", VoiceState::TYPE)?;
    std::thread::spawn(move || {
        loop {
            if let Ok(Some(message)) = voice.recv(Duration::from_secs(1))
                && let Ok(said) = message.parse::<VoiceState>()
            {
                let _ = line(
                    &says,
                    &format!("voice\t{}\t{:?}", monotonic_us(), said.state),
                );
            }
        }
    });
    let mut played = bus.subscribe_typed(SpeakerPlayed::TOPIC, "ring_film", SpeakerPlayed::TYPE)?;
    std::thread::spawn(move || {
        loop {
            if let Ok(Some(message)) = played.recv(Duration::from_secs(1))
                && let Ok(one) = message.parse::<SpeakerPlayed>()
            {
                let (now, level) = (monotonic_us(), one.level);
                let sounded = format!("{}\t{}\t{level}", one.start_us, one.end_us);
                let _ = line(&sounds, &format!("played\t{now}\t{sounded}"));
            }
        }
    });
    let mut told = Told::on(&bus)?;
    let boot = pai_turn_owner::BootId::new([1; 16]).map_err(io::Error::other)?;
    loop {
        told.look();
        if told.hears(monotonic_us()) != Hears::Yes {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        let senses = Senses {
            light: Some(RingLight::on_keeping(bus.root(), None)?),
            ..Senses::default()
        };
        let awake = Awake::new(&mut told, boot, 30, Arc::default());
        if let Err(error) = run_with_sink_senses(awake, boot, Film(film.clone()), Some(30), senses)
        {
            eprintln!("ring_film: {error}");
        }
    }
}
