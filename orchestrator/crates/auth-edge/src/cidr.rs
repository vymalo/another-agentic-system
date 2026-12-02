//! A CIDR range of peer addresses, and the rule that a trusted range is an internal one.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// Why a range was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CidrError {
    /// Not `address/prefix`.
    #[error("not an address and a prefix length, like 10.42.0.0/16")]
    Syntax,
    /// A prefix longer than the address.
    #[error("the prefix is longer than the address")]
    Prefix,
    /// A range that holds an address the Internet can reach, or that is the whole address space.
    #[error(
        "the range holds addresses outside private, loopback and link-local space: an edge is never reached from there"
    )]
    NotInternal,
}

/// An IP range: an address and a prefix length. The host bits of the address are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    addr: IpAddr,
    prefix: u8,
}

impl Cidr {
    /// Parses `10.42.0.0/16` or `fd00::/8`, and refuses a range that is not entirely internal.
    ///
    /// # Errors
    /// [`CidrError`].
    pub fn parse(text: &str) -> Result<Self, CidrError> {
        let (addr, prefix) = text.split_once('/').ok_or(CidrError::Syntax)?;
        let addr = IpAddr::from_str(addr.trim()).map_err(|_| CidrError::Syntax)?;
        let prefix: u8 = prefix.trim().parse().map_err(|_| CidrError::Syntax)?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        if prefix > max {
            return Err(CidrError::Prefix);
        }
        let cidr = Cidr { addr, prefix };
        if cidr.is_internal() {
            Ok(cidr)
        } else {
            Err(CidrError::NotInternal)
        }
    }

    /// Whether `ip` is in the range. An IPv4 address that arrived as an IPv4-mapped IPv6 one is
    /// read as IPv4, as a dual-stack listener reports it.
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip.to_canonical()) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                mask_v4(u32::from(net), self.prefix) == mask_v4(u32::from(ip), self.prefix)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                mask_v6(u128::from(net), self.prefix) == mask_v6(u128::from(ip), self.prefix)
            }
            _ => false,
        }
    }

    /// Whether every address of the range is private, loopback or link-local: the first and the
    /// last address of the range are checked, and the allowed spaces are each one block, so a range
    /// whose two ends are inside one block is inside it.
    fn is_internal(&self) -> bool {
        match self.addr {
            IpAddr::V4(net) => {
                let first = mask_v4(u32::from(net), self.prefix);
                let last = first | !prefix_v4(self.prefix);
                INTERNAL_V4.iter().any(|(block, len)| {
                    let (block, len) = (u32::from(*block), *len);
                    mask_v4(first, len) == block && mask_v4(last, len) == block
                })
            }
            IpAddr::V6(net) => {
                let first = mask_v6(u128::from(net), self.prefix);
                let last = first | !prefix_v6(self.prefix);
                INTERNAL_V6.iter().any(|(block, len)| {
                    let (block, len) = (u128::from(*block), *len);
                    mask_v6(first, len) == block && mask_v6(last, len) == block
                })
            }
        }
    }
}

impl fmt::Display for Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix)
    }
}

/// RFC 1918, RFC 6598 (carrier-grade NAT, where some clusters number their pods), loopback and
/// link-local.
const INTERNAL_V4: [(Ipv4Addr, u8); 6] = [
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(100, 64, 0, 0), 10),
    (Ipv4Addr::new(127, 0, 0, 0), 8),
    (Ipv4Addr::new(169, 254, 0, 0), 16),
];

/// Unique local (RFC 4193), link-local and loopback.
const INTERNAL_V6: [(Ipv6Addr, u8); 3] = [
    (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),
    (Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10),
    (Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 128),
];

fn prefix_v4(len: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(len)).unwrap_or(0)
}

fn mask_v4(value: u32, len: u8) -> u32 {
    value & prefix_v4(len)
}

fn prefix_v6(len: u8) -> u128 {
    u128::MAX.checked_shl(128 - u32::from(len)).unwrap_or(0)
}

fn mask_v6(value: u128, len: u8) -> u128 {
    value & prefix_v6(len)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn a_range_holds_what_its_prefix_says() {
        let net = Cidr::parse("10.42.0.0/16").unwrap();
        assert!(net.contains(ip("10.42.0.1")));
        assert!(net.contains(ip("10.42.255.254")));
        assert!(!net.contains(ip("10.43.0.1")));
        assert!(!net.contains(ip("fd00::1")));
        // the host bits of the address are ignored
        assert!(
            Cidr::parse("10.42.7.9/16")
                .unwrap()
                .contains(ip("10.42.0.1"))
        );
        // a /32 is one address
        let one = Cidr::parse("10.0.0.7/32").unwrap();
        assert!(one.contains(ip("10.0.0.7")) && !one.contains(ip("10.0.0.8")));
        // IPv6, and an IPv4 peer a dual-stack listener reports as IPv4-mapped
        assert!(Cidr::parse("fd00::/8").unwrap().contains(ip("fd12::5")));
        assert!(net.contains(ip("::ffff:10.42.0.9")));
        assert!(!net.contains(ip("::ffff:10.43.0.9")));
    }

    #[test]
    fn a_range_the_internet_can_reach_is_refused() {
        for text in [
            "0.0.0.0/0",
            "::/0",
            "8.8.8.0/24",
            "10.0.0.0/7",
            "172.15.0.0/12",
            "172.16.0.0/11",
            "192.168.0.0/15",
            "2001:db8::/32",
            "fc00::/6",
            "1.2.3.4/32",
        ] {
            assert_eq!(Cidr::parse(text), Err(CidrError::NotInternal), "{text}");
        }
        for text in [
            "10.0.0.0/8",
            "172.16.0.0/12",
            "172.31.255.255/32",
            "192.168.1.0/24",
            "100.64.0.0/10",
            "127.0.0.1/32",
            "169.254.0.0/16",
            "fd00::/8",
            "fe80::/10",
            "::1/128",
        ] {
            assert!(Cidr::parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn what_is_not_a_range_is_refused() {
        for text in [
            "",
            "10.0.0.1",
            "10.0.0.0/",
            "/8",
            "10.0.0.0/33",
            "fd00::/129",
            "x/8",
            "10.0.0.0/-1",
            "10.0.0.0/8/8",
        ] {
            assert!(Cidr::parse(text).is_err(), "{text:?}");
        }
        assert_eq!(Cidr::parse("10.0.0.0/33"), Err(CidrError::Prefix));
        assert_eq!(Cidr::parse("10.0.0.1"), Err(CidrError::Syntax));
    }
}
