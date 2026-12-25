//! The voice's own `reports_stop` and the skills' `dance` on the second
//! route (`PAI_VOICE_ROUTE=second`, the first builder at 19:48 on #1722:
//! a voice feature is done when it works here): each declared from the
//! flags the coordinator passes this worker, as `serve` declares them to
//! the chat, and run by the route's own runner ([`tool_runner`]).
use super::*;

/// With Parakeet through the relay no listener is kept open between lines,
/// so a quiet room holds no socket on our GPUs (the PM's 13:16 on #12464);
/// Nova through the relay, and Deepgram's own address whatever is chosen,
/// keep one, as before.
#[test]
fn parakeet_keeps_no_listener_open_between_lines() {
    use crate::second_config::{Key, Stt, SttModel};
    let relay = "https://relay.example.invalid/api/v1/ai";
    let mut config =
        crate::second_provider::services::tests::config_at("keeps-listener", "k", relay, relay);
    assert!(keeps_a_listener(&config), "nova through the relay");
    config.stt_model = SttModel::Parakeet;
    assert!(!keeps_a_listener(&config), "parakeet through the relay");
    // A spare Nova socket would make every line a conversation's, and Parakeet hear none.
    config.stt_model = SttModel::Split;
    assert!(!keeps_a_listener(&config), "the split through the relay");
    config.stt_model = SttModel::Parakeet;
    config.stt = Stt::Deepgram {
        key: Key::for_test("own"),
    };
    assert!(keeps_a_listener(&config), "Deepgram's own address is Nova");
}
