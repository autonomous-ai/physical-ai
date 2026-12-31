//! A stand-in for `pai-act` on the bus at the folder it is given, for tests in other languages
//! (`sdk/tests/test_bridge_client.py`): it refuses each line it is asked for, as on a muted lamp, and prints the ask as
//! one line of JSON. It prints `ready` first and ends with its input.
//!
//! It refuses since the bridge takes that from whoever answers its ask. That a line was said it takes only from the
//! lamp's own parts, as the kernel names them, so no stand-in can tell it that: `tests/bridge.rs` has those ends.
use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let root = std::env::args().nth(1).ok_or(io::ErrorKind::InvalidInput)?;
    let bus = pai_bus::Bus::new(root)?;
    let asks = pai_ipc::speak::fake_act(&bus, "pai-bridge.service", |_| "refused:shut");
    let mut out = io::stdout();
    writeln!(out, "ready")?;
    out.flush()?;
    std::thread::spawn(move || {
        for ask in asks {
            let told = serde_json::to_string(&ask).expect("an ask as JSON");
            writeln!(out, "{told}")
                .and_then(|()| out.flush())
                .expect("told");
        }
    });
    io::stdin().read_to_end(&mut Vec::new())?;
    Ok(())
}
