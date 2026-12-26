//! Whether somebody speaks at all: `pai-ears` has the model that knows a person from a motor, and is asked of each
//! line's sound (`ears/somebody`, contract 0.306). What it says goes with the line and changes nothing here.
use pai_bus::{Bus, service::Client};
use pai_msgs::Somebody;
use std::sync::mpsc;
use std::{io, thread, time::Duration};

/// A line, and its sound from the cleaned microphone.
pub struct Asked {
    pub line: String,
    pub sound: Vec<i16>,
}

/// Asks on a thread of its own, so that nothing waits for it. `told` gets each answer there is, in hundredths. It ends
/// when nobody can ask any more. An answer is of no use after `within`: the line has its words by then.
pub fn asker(
    bus: &Bus,
    within: Duration,
    told: impl Fn(String, u8) + Send + 'static,
) -> io::Result<mpsc::Sender<Asked>> {
    let service = Somebody::SERVICE;
    // Off Linux no kernel names a server, and a test is no service.
    let mut ears = if cfg!(all(target_os = "linux", not(test))) {
        Client::new_private_from(
            bus,
            service,
            Somebody::TYPE,
            crate::ear::NAME,
            Somebody::SERVER,
        )?
    } else {
        Client::new_private(bus, service, Somebody::TYPE, crate::ear::NAME)?
    };
    let (asks, asked) = mpsc::channel::<Asked>();
    thread::spawn(move || {
        for (count, Asked { line, sound }) in asked.iter().enumerate() {
            let (id, body) = (format!("{line}-{count}"), serde_json::json!({}));
            let sound: Vec<u8> = sound.iter().flat_map(|one| one.to_le_bytes()).collect();
            // Nobody there, or too late: the line goes without.
            let Ok((answer, _)) = ears.call_attached(&id, &body, Some(&sound), 0, within) else {
                continue;
            };
            if let Ok(somebody) = serde_json::from_value::<Somebody>(answer)
                && somebody.check().is_ok()
                && let Some(sure) = somebody.sure
            {
                told(line, (sure * 100.0).round() as u8);
            }
        }
    });
    Ok(asks)
}
