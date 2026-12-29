//! The socket, and whom it listens to: the lamp's physical LAN only (`pai_msgs::lan`), and the
//! addresses `LAMPS_TO` names, which are how two virtual lamps on one host reach each other.
use crate::link::{Datagram, MOST_BYTES, PORT};
use pai_msgs::lan::OnLink;
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    os::fd::{AsFd, BorrowedFd},
};

/// `LAMPS_PORT` and `LAMPS_TO`, as lite reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub port: u16,
    /// Empty: the broadcast address of each physical network.
    pub to: Vec<SocketAddr>,
}

impl Settings {
    /// An error for a value that can't be read: a test port misspelt must not become the real one.
    pub fn read(port: Option<&str>, to: Option<&str>) -> io::Result<Self> {
        let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidInput, what.to_owned());
        let port = match port.map(str::trim).filter(|p| !p.is_empty()) {
            None => PORT,
            Some(p) => p
                .parse()
                .ok()
                .filter(|p| *p != 0)
                .ok_or_else(|| bad("LAMPS_PORT is not a port"))?,
        };
        let mut named = Vec::new();
        for one in to.unwrap_or_default().split(',').map(str::trim) {
            if one.is_empty() {
                continue;
            }
            named.push(
                one.to_socket_addrs()
                    .ok()
                    .and_then(|mut all| all.find(SocketAddr::is_ipv4))
                    .ok_or_else(|| bad("LAMPS_TO is not host:port, one or more with commas"))?,
            );
        }
        Ok(Self { port, to: named })
    }

    /// Where a message for all goes now.
    pub fn targets(&self, on_link: &OnLink) -> Vec<SocketAddr> {
        if !self.to.is_empty() {
            return self.to.clone();
        }
        let mut all: Vec<SocketAddr> = on_link
            .broadcasts()
            .map(|ip| SocketAddr::from((ip, self.port)))
            .collect();
        all.sort();
        all.dedup();
        all
    }

    /// What the socket listens on: loopback alone where every lamp named is on it, so that no test run hears or answers a
    /// network.
    pub fn listens_on(&self) -> Ipv4Addr {
        if !self.to.is_empty() && self.to.iter().all(|to| to.ip().is_loopback()) {
            Ipv4Addr::LOCALHOST
        } else {
            Ipv4Addr::UNSPECIFIED
        }
    }

    /// Whether a datagram from `from` is a lamp's to hear. Loopback only from an address named in
    /// `LAMPS_TO`; anything else from a subnet of a physical interface, never a VPN's or a bridge's.
    pub fn admits(&self, from: SocketAddr, on_link: &OnLink) -> bool {
        if from.ip().is_loopback() {
            return self.to.contains(&from);
        }
        on_link.holds(from.ip())
    }
}

pub struct Socket {
    socket: UdpSocket,
    pub settings: Settings,
}

impl Socket {
    pub fn open(settings: Settings) -> io::Result<Self> {
        let socket = UdpSocket::bind((settings.listens_on(), settings.port))?;
        socket.set_broadcast(true)?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, settings })
    }

    /// A datagram that can't go (the network is down, a lamp gone) is dropped: it is said again.
    pub fn send(&self, datagram: &Datagram) {
        let _ = self.socket.send_to(&datagram.bytes, datagram.to);
    }

    /// The next datagram from a lamp; `None` when there is none waiting. A longer one than any
    /// frame is read short by one byte more than the limit, which the link then drops.
    pub fn receive(&self, on_link: &OnLink) -> io::Result<Option<(Vec<u8>, SocketAddr)>> {
        let mut bytes = [0; MOST_BYTES + 1];
        // Strangers' datagrams are skipped, a bounded number at a turn.
        for _ in 0..64 {
            match self.socket.recv_from(&mut bytes) {
                Ok((length, from)) if self.settings.admits(from, on_link) => {
                    return Ok(Some((bytes[..length].to_vec(), from)));
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
}

impl AsFd for Socket {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod tests;
