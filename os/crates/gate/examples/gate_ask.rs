//! Trial only: asks `gate/mute` as the button, a hand or a computer does.
use pai_msgs::{GateMuteBy, GateMuteReply, GateMuteRequest, MuteReason, MutedBy};
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (muted, reason, muted_by, by) = match args[2].as_str() {
        "mute" => (true, None, Some(MutedBy::Button), GateMuteBy::Button),
        "sleep" => (true, Some(MuteReason::Sleep), Some(MutedBy::Sleep), GateMuteBy::Button),
        "computer" => (true, None, None, GateMuteBy::Computer),
        "lift" => (false, None, None, GateMuteBy::Button),
        other => panic!("{other}"),
    };
    let bus = pai_bus::Bus::new(&args[1]).unwrap();
    let body = serde_json::to_value(GateMuteRequest { muted, reason, muted_by, by }).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let answer = pai_bus::service::Client::new_private(&bus, GateMuteRequest::SERVICE, GateMuteRequest::STEM, "trial")
            .unwrap()
            .call(&format!("ask-{}", pai_bus::monotonic_us()), &body, Duration::from_secs(1));
        match answer {
            Ok(reply) => {
                let reply: GateMuteReply = serde_json::from_value(reply).unwrap();
                assert!(reply.kept && reply.muted == muted, "{reply:?}");
                return;
            }
            Err(error) => assert!(Instant::now() < until, "{error}"),
        }
    }
}
