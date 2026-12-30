//! Which address this PC has at home, and who may ask it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// An address that is kept for examples and belongs to nobody. Nothing is sent there.
const NOBODY: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);

/// The address of this PC in the home network; none when it is in no such network.
#[must_use]
pub fn own_address() -> Option<Ipv4Addr>
{
    // Windows chooses the way to an address without sending anything, and says from where.
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(NOBODY).ok()?;
    return match socket.local_addr().ok()?
    {
        SocketAddr::V4(own) if own.ip().is_private() => Some(*own.ip()),
        _ => None,
    };
}

/// Whether somebody is at home as well, or this PC itself.
pub(crate) fn is_at_home(caller: SocketAddr) -> bool
{
    return match caller.ip()
    {
        IpAddr::V4(address) => address.is_private() || address.is_loopback(),
        IpAddr::V6(_) => false,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn only_the_home_network_is_answered()
    {
        let from = |address: &str| return is_at_home(format!("{address}:5000").parse().expect("an address"));
        assert!(from("192.168.1.20") && from("10.0.0.7") && from("172.16.4.4") && from("127.0.0.1"));
        assert!(!from("8.8.8.8") && !from("172.32.0.1") && !from("169.254.3.3") && !from("[2001:db8::1]"));
    }

    #[test]
    fn the_own_address_is_one_of_a_home_network()
    {
        assert!(own_address().is_none_or(|address| return address.is_private()));
    }
}
