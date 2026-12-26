//! `voice/mute` as released programs read it, told by the bridge while the
//! gate keeps the mute and the old voice still runs beside it.
//!
//! Muted when the gate says so, when the old voice says so (it shuts its own
//! microphones and camera by a hand the gate may have missed), or when the
//! gate says nothing. Otherwise open.

use crate::feeds::{MUTE_LAPSE_US, VoiceFrom};
use pai_bus::{Bus, Header, Kind, Message, Subscriber};
use pai_msgs::VoiceMute;
use serde_json::{Value, json};
use std::{
    io,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// The voice's service, the writer of the old `voice/mute` on a lamp.
const OLD_VOICE: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-voice.service", "root")];
/// How often an unchanged word is told again.
const AGAIN_US: u64 = 1_000_000;
/// Each of the two readers' wait in turn.
const WAIT: Duration = Duration::from_millis(50);

/// What the gate and the old voice last said, and what was last told.
#[derive(Default)]
pub struct OldMute {
    gate: Option<(u64, Value)>,
    voice: Option<(u64, Value)>,
    told: Option<(u64, Value)>,
    sequence: u64,
}

impl OldMute {
    pub fn gate_said(&mut self, at_us: u64, said: Value) {
        self.gate = Some((at_us, said));
    }

    pub fn voice_said(&mut self, at_us: u64, said: Value) {
        self.voice = Some((at_us, said));
    }

    /// The word at `now_us`.
    fn word(&self, now_us: u64) -> Value {
        let fresh = |word: &Option<(u64, Value)>| {
            word.as_ref()
                .filter(|(at_us, _)| now_us.saturating_sub(*at_us) < MUTE_LAPSE_US)
                .map(|(_, said)| said.clone())
        };
        let shut = fresh(&self.voice).filter(|voice| voice["muted"] == true);
        let gate = fresh(&self.gate);
        match gate.as_ref().and_then(|gate| gate["muted"].as_bool()) {
            Some(false) => shut.or(gate),
            Some(true) => gate,
            // Silent, or a word of it that can't be read: muted, and why if
            // the old voice says so.
            None => shut.or_else(|| Some(json!({"muted": true}))),
        }
        .unwrap_or_else(|| json!({"muted": true}))
    }

    /// Takes over the words another has heard.
    pub fn hear(&mut self, heard: &Mutex<OldMute>) {
        let heard = locked(heard);
        self.gate.clone_from(&heard.gate);
        self.voice.clone_from(&heard.voice);
    }

    /// The message to tell now: on a change, and once a second.
    pub fn tells(&mut self, now_us: u64, unix_ms: u64) -> Option<Message> {
        let word = self.word(now_us);
        if let Some((at_us, told)) = &self.told
            && *told == word
            && now_us.saturating_sub(*at_us) < AGAIN_US
        {
            return None;
        }
        self.told = Some((now_us, word.clone()));
        self.sequence += 1;
        Some(Message {
            header: Header {
                topic: VoiceMute::TOPIC.to_owned(),
                kind: Kind::Latest,
                enc: pai_bus::JSON.to_owned(),
                type_name: Some(VoiceMute::TYPE.to_owned()),
                source: crate::feeds::NAME.to_owned(),
                boot: format!("{:016x}", std::process::id()),
                seq: self.sequence,
                at_us: now_us,
                at_unix_ms: unix_ms,
                expires_ms: Some(MUTE_LAPSE_US / 1_000),
                clock: None,
            },
            payload: serde_json::to_vec(&word).ok()?,
            gap: 0,
            publisher_restarted: false,
            expired: false,
        })
    }
}

/// The two subscribers it is told from.
pub struct Ears {
    gate: Subscriber,
    voice: Subscriber,
    from: VoiceFrom,
}

impl Ears {
    pub fn on(bus: &Bus, from: VoiceFrom) -> io::Result<Self> {
        let on = |topic, writers| match from {
            VoiceFrom::Service => {
                bus.subscribe_from(topic, crate::feeds::NAME, VoiceMute::TYPE, writers)
            }
            VoiceFrom::Simulator => bus.subscribe_typed(topic, crate::feeds::NAME, VoiceMute::TYPE),
        };
        Ok(Self {
            gate: on(VoiceMute::GATE_TOPIC, VoiceMute::GATE_WRITERS)?,
            voice: on(VoiceMute::TOPIC, OLD_VOICE)?,
            from,
        })
    }

    /// The kept words, for a client that joins before anyone speaks again.
    pub fn kept(&mut self, mute: &Mutex<OldMute>) {
        if let Ok(Some(message)) = self.gate.latest() {
            take(self.from, "gate", &message, |at, said| {
                locked(mute).gate_said(at, said)
            });
        }
        if let Ok(Some(message)) = self.voice.latest() {
            take(self.from, "voice", &message, |at, said| {
                locked(mute).voice_said(at, said)
            });
        }
    }

    /// The next words of the two, waited for a moment each.
    pub fn listen(&mut self, mute: &Mutex<OldMute>) {
        match self.gate.recv(WAIT) {
            Ok(Some(message)) => {
                take(self.from, "gate", &message, |at, said| {
                    locked(mute).gate_said(at, said)
                });
            }
            Ok(None) => {}
            Err(_) => std::thread::sleep(WAIT),
        }
        match self.voice.recv(WAIT) {
            Ok(Some(message)) => {
                take(self.from, "voice", &message, |at, said| {
                    locked(mute).voice_said(at, said)
                });
            }
            Ok(None) => {}
            Err(_) => std::thread::sleep(WAIT),
        }
    }
}

fn locked(mute: &Mutex<OldMute>) -> MutexGuard<'_, OldMute> {
    mute.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A message's word, unless a simulator's was said by another part.
fn take(from: VoiceFrom, by: &str, message: &Message, keep: impl FnOnce(u64, Value)) {
    if message.expired || (from == VoiceFrom::Simulator && message.header.source != by) {
        return;
    }
    // One that can't be read takes the place of the word before it, so the
    // gate's shuts.
    keep(message.header.at_us, message.json().unwrap_or(Value::Null));
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u64 = 100_000_000;

    fn open() -> Value {
        json!({"muted": false})
    }

    fn asleep() -> Value {
        json!({"muted": true, "reason": "sleep", "muted_by": "sleep"})
    }

    #[test]
    fn muted_when_either_says_so_and_when_the_gate_says_nothing() {
        let mut mute = OldMute::default();
        assert_eq!(mute.word(AT), json!({"muted": true}), "nobody spoke yet");
        // Before the gate spoke, and the old voice's reason kept.
        mute.voice_said(AT, asleep());
        assert_eq!(mute.word(AT), asleep());
        // The old voice's "open" never opens a silent gate.
        mute.voice_said(AT, open());
        assert_eq!(mute.word(AT), json!({"muted": true}));
        mute.gate_said(AT, open());
        assert_eq!(mute.word(AT), open());
        // A hand the gate missed: the old voice has shut.
        mute.voice_said(AT, asleep());
        assert_eq!(mute.word(AT), asleep());
        // A computer's mute, which the old voice doesn't follow.
        mute.voice_said(AT, open());
        mute.gate_said(AT, json!({"muted": true, "control": true}));
        assert_eq!(mute.word(AT), json!({"muted": true, "control": true}));
        // A gate that went silent, however open it was.
        mute.gate_said(AT, open());
        assert_eq!(mute.word(AT + MUTE_LAPSE_US), json!({"muted": true}));
        // The old voice gone: the gate's word alone.
        mute.gate_said(AT + MUTE_LAPSE_US, open());
        mute.voice_said(AT, asleep());
        assert_eq!(mute.word(AT + MUTE_LAPSE_US), open());
    }

    #[test]
    fn a_gate_word_that_cannot_be_read_shuts_at_once() {
        let root = std::env::temp_dir().join(format!("om{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut gate = bus
            .publisher_declared(VoiceMute::GATE_TOPIC, &VoiceMute::declaration(), "gate")
            .unwrap();
        let mut ears = Ears::on(&bus, VoiceFrom::Simulator).unwrap();
        let mute = Mutex::new(OldMute::default());
        gate.publish_json(bus.now().monotonic_us, &open()).unwrap();
        ears.listen(&mute);
        assert_eq!(locked(&mute).word(bus.now().monotonic_us), open());
        gate.publish_bytes(bus.now().monotonic_us, pai_bus::JSON, b"{not json")
            .unwrap();
        ears.listen(&mute);
        assert_eq!(
            locked(&mute).word(bus.now().monotonic_us),
            json!({"muted": true})
        );
        drop(ears);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_change_is_told_at_once_and_an_unchanged_word_once_a_second() {
        let mut mute = OldMute::default();
        mute.gate_said(AT, open());
        let first = mute.tells(AT, 1).expect("told");
        assert_eq!(first.header.topic, "voice/mute");
        assert_eq!(first.json().unwrap(), json!({"muted": false}));
        assert!(mute.tells(AT + 1, 1).is_none());
        assert!(mute.tells(AT + AGAIN_US, 1).is_some());
        mute.gate_said(AT + AGAIN_US, json!({"muted": true}));
        assert!(mute.tells(AT + AGAIN_US + 1, 1).is_some());
    }
}
