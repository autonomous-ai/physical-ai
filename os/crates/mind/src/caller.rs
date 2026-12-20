//! Who is on the other end of the chat door. The mind acts at the person's priority for a line,
//! and contract 0.1 lets only the parts that speak for a person claim it, known by their unit. So
//! on Linux a caller inside a systemd service other than the voice's (an agent's task, an app, any
//! other part) is refused. A caller in no service (a login session) is refused too where systemd
//! runs the host, as on a lamp: only the voice hands the mind a line there. It is taken only where
//! no systemd runs (the simulator's container), or when the door is opened to it by hand
//! (`--login-callers`, for a test). The caller is found as the kernel says: its socket's inode in
//! `/proc/net/tcp`, the process holding that socket, and its cgroup. Off Linux (the simulator on a
//! developer's machine) every loopback caller is in no service, and no systemd runs there.
use std::net::{IpAddr, SocketAddr};

/// The one service that may hand the mind a line.
pub const VOICE_UNIT: &str = "pai-voice.service";

/// What the kernel says of a caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// Inside this systemd service.
    Service(String),
    /// In no service.
    NoService,
    /// Not found: refused.
    Unknown,
}

/// Whether this caller may hand the mind a line: the voice's service, and a caller in no service
/// only when `login_callers` (see [`login_callers`]).
pub fn allowed(caller: &Caller, login_callers: bool) -> bool {
    match caller {
        Caller::Service(unit) => unit == VOICE_UNIT,
        Caller::NoService => login_callers,
        Caller::Unknown => false,
    }
}

/// Whether a caller in no service is taken: when asked by hand (`--login-callers`), or where no
/// systemd runs the host (its `/run/systemd/system`, as `sd_booted` looks). On a lamp neither
/// holds, so a login session can't hand the mind a line at the person's priority.
pub fn login_callers(asked: bool) -> bool {
    asked || !std::path::Path::new("/run/systemd/system").is_dir()
}

/// An address as `/proc/net/tcp` and `tcp6` write it: each 32-bit word of the address in the
/// host's byte order, in hex, then the port.
pub fn proc_address(address: SocketAddr) -> String {
    let words = |octets: &[u8]| -> String {
        octets
            .chunks(4)
            .map(|word| {
                format!(
                    "{:08X}",
                    u32::from_ne_bytes([word[0], word[1], word[2], word[3]])
                )
            })
            .collect()
    };
    let ip = match address.ip() {
        IpAddr::V4(ip) => words(&ip.octets()),
        IpAddr::V6(ip) => words(&ip.octets()),
    };
    format!("{ip}:{:04X}", address.port())
}

/// The inode of the socket whose own end is `peer` and whose other end is `local`, in a
/// `/proc/net/tcp` table.
pub fn socket_inode(table: &str, peer: SocketAddr, local: SocketAddr) -> Option<u64> {
    let (peer, local) = (proc_address(peer), proc_address(local));
    table.lines().skip(1).find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        (fields.len() > 9 && fields[1] == peer && fields[2] == local)
            .then(|| fields[9].parse().ok())
            .flatten()
    })
}

/// The systemd service a process's cgroup file names, if any: the innermost `*.service`.
pub fn service_of(cgroup: &str) -> Option<String> {
    cgroup
        .lines()
        .filter_map(|line| line.splitn(3, ':').nth(2))
        .flat_map(|path| path.split('/'))
        .rfind(|part| part.ends_with(".service"))
        .map(str::to_owned)
}

/// The caller at `peer`, as the kernel says. Blocking: it reads `/proc`.
#[cfg(target_os = "linux")]
pub fn of(peer: SocketAddr, local: SocketAddr) -> Caller {
    let table = if peer.is_ipv4() {
        "/proc/net/tcp"
    } else {
        "/proc/net/tcp6"
    };
    let Some(inode) = std::fs::read_to_string(table)
        .ok()
        .and_then(|text| socket_inode(&text, peer, local))
    else {
        return Caller::Unknown;
    };
    let wanted = format!("socket:[{inode}]");
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return Caller::Unknown;
    };
    // Each process with its cgroup's service. The voice's own are looked at first (a cgroup file
    // is one small read; a process's fds are many), so the voice is found at once and the rest
    // are scanned only for a caller that isn't it.
    let mut voice = Vec::new();
    let mut others = Vec::new();
    for process in processes.flatten() {
        let name = process.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let service = std::fs::read_to_string(format!("/proc/{pid}/cgroup"))
            .ok()
            .and_then(|cgroup| service_of(&cgroup));
        if service.as_deref() == Some(VOICE_UNIT) {
            voice.push((pid.to_owned(), service));
        } else {
            others.push((pid.to_owned(), service));
        }
    }
    for (pid, service) in voice.into_iter().chain(others) {
        let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
            continue;
        };
        let holds = fds.flatten().any(|fd| {
            std::fs::read_link(fd.path()).is_ok_and(|target| target.as_os_str() == wanted.as_str())
        });
        if holds {
            return service.map_or(Caller::NoService, Caller::Service);
        }
    }
    Caller::Unknown
}

/// Off Linux no kernel table names the caller: the simulator on a developer's machine.
#[cfg(not(target_os = "linux"))]
pub fn of(_peer: SocketAddr, _local: SocketAddr) -> Caller {
    Caller::NoService
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernels_table_finds_the_callers_socket() {
        let peer: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        let local: SocketAddr = "127.0.0.1:18454".parse().unwrap();
        let (p, l) = (proc_address(peer), proc_address(local));
        if cfg!(target_endian = "little") {
            assert_eq!(p, "0100007F:A112");
            assert_eq!(l, "0100007F:4816");
        }
        let table = format!(
            "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
             0: {l} 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 111 1\n\
             1: {l} {p} 01 00000000:00000000 00:00000000 00000000     0        0 222 1\n\
             2: {p} {l} 01 00000000:00000000 00:00000000 00000000     0        0 333 1\n"
        );
        assert_eq!(socket_inode(&table, peer, local), Some(333));
        assert_eq!(
            socket_inode(&table, local, "127.0.0.1:1".parse().unwrap()),
            None
        );
        let v6: SocketAddr = "[::1]:7".parse().unwrap();
        if cfg!(target_endian = "little") {
            assert_eq!(proc_address(v6), "00000000000000000000000001000000:0007");
        }
    }

    #[test]
    fn only_the_voices_service_may_hand_a_line_and_no_service_only_when_opened_to_it() {
        let voice = "0::/system.slice/pai-voice.service\n";
        assert_eq!(service_of(voice).as_deref(), Some(VOICE_UNIT));
        let app = "0::/pai.slice/pai-apps.slice/pai-app@clock.service\n";
        assert_eq!(service_of(app).as_deref(), Some("pai-app@clock.service"));
        assert_eq!(
            service_of("0::/user.slice/user-0.slice/session-3.scope\n"),
            None
        );
        assert_eq!(service_of("0::/\n"), None);
        for login in [false, true] {
            assert!(allowed(&Caller::Service(VOICE_UNIT.into()), login));
            assert!(!allowed(
                &Caller::Service("pai-tasks.service".into()),
                login
            ));
            assert!(!allowed(&Caller::Unknown, login));
        }
        // A login session: refused on a lamp, taken only when the door is opened to it.
        assert!(!allowed(&Caller::NoService, false));
        assert!(allowed(&Caller::NoService, true));
        assert!(login_callers(true));
    }
}
