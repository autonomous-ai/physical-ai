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
use std::{io, time::Duration};

/// The voice's service, the writer of the old `voice/mute` on a lamp.
const OLD_VOICE: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-voice.service", "root")];
/// How long after it began a gate not yet heard is still waited for: it says
/// its mute every second.
const FIRST_WORD_US: u64 = 1_500_000;
/// How often an unchanged word is told again.
const AGAIN_US: u64 = 1_000_000;
/// Each of the two readers' wait in turn.
const WAIT: Duration = Duration::from_millis(50);

/// What the gate and the old voice last said, and what was last told.
pub struct OldMute {
    began_us: u64,
    gate: Option<(u64, Value)>,
    voice: Option<(u64, Value)>,
    told: Option<(u64, Value)>,
    sequence: u64,
}

impl OldMute {
    pub fn new(now_us: u64) -> Self {
        Self {
            began_us: now_us,
            gate: None,
            voice: None,
            told: None,
            sequence: 0,
        }
    }

    pub fn gate_said(&mut self, at_us: u64, said: Value) {
        self.gate = Some((at_us, said));
    }

    pub fn voice_said(&mut self, at_us: u64, said: Value) {
        self.voice = Some((at_us, said));
    }

    /// The word at `now_us`, none while the gate's first is still waited for.
    fn word(&self, now_us: u64) -> Option<Value> {
        let fresh = |word: &Option<(u64, Value)>| {
            word.as_ref()
                .filter(|(at_us, _)| now_us.saturating_sub(*at_us) < MUTE_LAPSE_US)
                .map(|(_, said)| said.clone())
        };
        let Some(gate) = fresh(&self.gate) else {
            let waited = now_us.saturating_sub(self.began_us) >= FIRST_WORD_US;
            return (waited || self.gate.is_some()).then(|| json!({"muted": true}));
        };
        Some(match gate["muted"].as_bool() {
            Some(true) => gate,
            Some(false) => fresh(&self.voice)
                .filter(|voice| voice["muted"] == true)
                .unwrap_or(gate),
            None => json!({"muted": true}),
        })
    }

    /// The message to tell now: on a change, and once a second.
    pub fn tells(&mut self, now_us: u64, unix_ms: u64) -> Option<Message> {
        let word = self.word(now_us)?;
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
    pub fn kept(&mut self, mute: &mut OldMute) {
        if let Ok(Some(message)) = self.gate.latest() {
            take(self.from, "gate", &message, |at, said| {
                mute.gate_said(at, said)
            });
        }
        if let Ok(Some(message)) = self.voice.latest() {
            take(self.from, "voice", &message, |at, said| {
                mute.voice_said(at, said)
            });
        }
    }

    /// The next words of the two, waited for a moment each.
    pub fn listen(&mut self, mute: &mut OldMute) {
        match self.gate.recv(WAIT) {
            Ok(Some(message)) => {
                take(self.from, "gate", &message, |at, said| {
                    mute.gate_said(at, said)
                });
            }
            Ok(None) => {}
            Err(_) => std::thread::sleep(WAIT),
        }
        match self.voice.recv(WAIT) {
            Ok(Some(message)) => {
                take(self.from, "voice", &message, |at, said| {
                    mute.voice_said(at, said)
                });
            }
            Ok(None) => {}
            Err(_) => std::thread::sleep(WAIT),
        }
    }
}

/// A message's word, unless a simulator's was said by another part.
fn take(from: VoiceFrom, by: &str, message: &Message, keep: impl FnOnce(u64, Value)) {
    if message.expired || (from == VoiceFrom::Simulator && message.header.source != by) {
        return;
    }
    if let Ok(said) = message.json() {
        keep(message.header.at_us, said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u64 = 100_000_000;

    fn said(mute: &OldMute, now_us: u64) -> Value {
        mute.word(now_us).expect("a word")
    }

    #[test]
    fn muted_when_either_says_so_and_when_the_gate_says_nothing() {
        let mut mute = OldMute::new(AT);
        assert_eq!(mute.word(AT), None, "the gate's first word is waited for");
        assert_eq!(said(&mute, AT + FIRST_WORD_US), json!({"muted": true}));
        let asleep = json!({"muted": true, "reason": "sleep", "muted_by": "sleep"});
        // The old voice's "open" never opens a silent gate.
        mute.voice_said(AT, json!({"muted": false}));
        assert_eq!(said(&mute, AT + FIRST_WORD_US), json!({"muted": true}));
        mute.gate_said(AT, json!({"muted": false}));
        assert_eq!(said(&mute, AT), json!({"muted": false}));
        // A hand the gate missed: the old voice has shut.
        mute.voice_said(AT, asleep.clone());
        assert_eq!(said(&mute, AT), asleep);
        // A computer's mute, which the old voice doesn't follow.
        mute.voice_said(AT, json!({"muted": false}));
        mute.gate_said(AT, json!({"muted": true, "control": true}));
        assert_eq!(said(&mute, AT), json!({"muted": true, "control": true}));
        // A gate that went silent, however open it was.
        mute.gate_said(AT, json!({"muted": false}));
        assert_eq!(said(&mute, AT + MUTE_LAPSE_US), json!({"muted": true}));
        // The old voice gone: the gate's word alone.
        mute.gate_said(AT + MUTE_LAPSE_US, json!({"muted": false}));
        mute.voice_said(AT, asleep);
        assert_eq!(said(&mute, AT + MUTE_LAPSE_US), json!({"muted": false}));
    }

    #[test]
    fn a_change_is_told_at_once_and_an_unchanged_word_once_a_second() {
        let mut mute = OldMute::new(AT);
        mute.gate_said(AT, json!({"muted": false}));
        let first = mute.tells(AT, 1).expect("told");
        assert_eq!(first.header.topic, "voice/mute");
        assert_eq!(first.json().unwrap(), json!({"muted": false}));
        assert!(mute.tells(AT + 1, 1).is_none());
        assert!(mute.tells(AT + AGAIN_US, 1).is_some());
        mute.gate_said(AT + AGAIN_US, json!({"muted": true}));
        assert!(mute.tells(AT + AGAIN_US + 1, 1).is_some());
    }
}
