//! `pai-sound`: the speaker, microphone 2 and the canceller between them (`docs/hear-and-speak.md`). It runs until
//! SIGTERM or SIGINT, and then says that it stops on purpose.
use std::{path::PathBuf, process::ExitCode};

const USAGE: &str = "usage: pai-sound [--speaker ALSA_NAME] [--microphone ALSA_NAME] [--bus-root ABSOLUTE_DIR]\n\
  --speaker     the loudspeaker (plug:device_speaker)\n\
  --microphone  microphone 2 (plug:device_micro2)\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";

struct Args {
    root: PathBuf,
    speaker: String,
    microphone: String,
}

fn args(mut given: impl Iterator<Item = String>) -> Option<Args> {
    let mut args = Args {
        root: pai_env::var_os("PAI_BUS_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/run/pai-bus")),
        speaker: "plug:device_speaker".into(),
        microphone: "plug:device_micro2".into(),
    };
    while let Some(name) = given.next() {
        let value = given.next().filter(|value| !value.is_empty())?;
        match name.as_str() {
            "--bus-root" => args.root = value.into(),
            "--speaker" => args.speaker = value,
            "--microphone" => args.microphone = value,
            _ => return None,
        }
    }
    args.root.is_absolute().then_some(args)
}

#[cfg(target_os = "linux")]
mod lamp {
    use super::Args;
    use pai_audio::{RENDER_SAMPLES, device::AlsaCapture, pcm::open_queue};
    use pai_bus::Bus;
    use pai_sound::{card::Card, serve::serve, volume::Volume};
    use std::{
        fs, io,
        sync::{Arc, atomic::AtomicBool},
    };

    /// HAT v2's ReSpeaker Lite, as the USB names it. Its 40 ms ring came within 1 ms of running dry with one block
    /// ahead (#12233), so it is given two.
    const RESPEAKER_LITE: (&str, &str) = ("2886", "0019");

    fn respeaker_lite_here() -> bool {
        let Ok(devices) = fs::read_dir("/sys/bus/usb/devices") else {
            return false;
        };
        devices.flatten().any(|device| {
            let is = |name: &str, id: &str| {
                fs::read_to_string(device.path().join(name)).is_ok_and(|text| text.trim() == id)
            };
            is("idVendor", RESPEAKER_LITE.0) && is("idProduct", RESPEAKER_LITE.1)
        })
    }

    fn open_speaker(name: &str) -> io::Result<Card> {
        let (queue, format) =
            open_queue(name, true).map_err(|error| io::Error::other(error.to_string()))?;
        let holds_two = format.buffer_frames >= (RENDER_SAMPLES * 3) as i64;
        let ahead = if holds_two && respeaker_lite_here() {
            RENDER_SAMPLES * 2
        } else {
            RENDER_SAMPLES
        };
        Ok(Card { queue, ahead })
    }

    pub fn run(args: &Args) -> io::Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
        signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
        let bus = Bus::new(args.root.clone())?;
        let _volume = Volume::from_environment(&bus);
        let speaker = || open_speaker(&args.speaker);
        serve::<AlsaCapture>(&bus, &args.microphone, speaker, &stop)
    }
}

#[cfg(not(target_os = "linux"))]
mod lamp {
    pub fn run(args: &super::Args) -> std::io::Result<()> {
        Err(std::io::Error::other(format!(
            "{} and {} on {} need the lamp's Linux",
            args.speaker,
            args.microphone,
            args.root.display()
        )))
    }
}

fn main() -> ExitCode {
    let Some(args) = args(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match lamp::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-sound: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
