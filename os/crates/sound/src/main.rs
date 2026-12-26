//! `pai-sound`: the speaker, microphone 2 and the canceller between them (`docs/hear-and-speak.md`). It runs until
//! SIGTERM or SIGINT, and then says that it stops on purpose.
use pai_bus::Bus;
use pai_sound::{serve::serve, virtual_lamp, volume::Volume};
use std::{
    io,
    path::PathBuf,
    process::ExitCode,
    sync::{Arc, atomic::AtomicBool},
};

const USAGE: &str = "usage: pai-sound [--speaker ALSA_NAME] [--microphone ALSA_NAME] [--bus-root ABSOLUTE_DIR]\n\
  --speaker     the loudspeaker (plug:device_speaker), or bus:speaker1 for pai-sim's\n\
  --microphone  microphone 2 (plug:device_micro2), or bus:mic1 for pai-sim's\n\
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
    use pai_audio::{RENDER_SAMPLES, pcm::open_queue};
    use pai_sound::card::Card;
    use std::{fs, io};

    pub type Microphone = pai_audio::device::AlsaCapture;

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

    pub fn speaker(name: &str) -> io::Result<Card> {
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
}

fn run(args: &Args) -> io::Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let bus = Bus::new(args.root.clone())?;
    let _volume = Volume::from_environment(&bus);
    let speaker = || {
        if args.speaker == virtual_lamp::SPEAKER {
            return virtual_lamp::speaker(&bus);
        }
        #[cfg(target_os = "linux")]
        return lamp::speaker(&args.speaker);
        #[cfg(not(target_os = "linux"))]
        Err(io::Error::other("it needs the lamp's Linux"))
    };
    if args.microphone == virtual_lamp::MICROPHONE {
        let root = args.root.to_str();
        let root = root.ok_or_else(|| io::Error::other("the bus's directory has no plain name"))?;
        return serve::<virtual_lamp::BusMicrophone>(&bus, root, || {}, speaker, &stop);
    }
    #[cfg(target_os = "linux")]
    return {
        let mut level =
            pai_microphone_level::Level::installed(|robot| robot.voice.microphone_level);
        serve::<lamp::Microphone>(
            &bus,
            &args.microphone,
            || level.set().iter().for_each(|says| pai_sound::log(says)),
            speaker,
            &stop,
        )
    };
    #[cfg(not(target_os = "linux"))]
    Err(io::Error::other(format!(
        "{} needs the lamp's Linux",
        args.microphone
    )))
}

fn main() -> ExitCode {
    let Some(args) = args(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-sound: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
