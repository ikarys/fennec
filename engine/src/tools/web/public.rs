//! Only lets requests reach the Internet: a page must not lead the agent to a service of this machine or of its
//! network. Every address goes through here, those of redirections too.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};

use ureq::Error;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

/// Finds addresses as usual, and refuses the private ones.
#[derive(Debug, Default)]
pub struct Public(DefaultResolver);

impl Resolver for Public {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        if found.iter().all(|address| is_public(address.ip())) {
            return Ok(found);
        }
        let host = uri.host().unwrap_or_default();
        Err(io::Error::other(format!(
            "{host} is on this machine or on its network, not on the Internet"
        ))
        .into())
    }
}

/// Whether an address is on the Internet.
// ponytail: another machine of the network with a public IPv6 passes; the network wall of the sandbox will settle it.
pub fn is_public(ip: IpAddr) -> bool {
    let may_be = match ip.to_canonical() {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    };
    may_be && !is_ours(ip)
}

/// Whether an address is one of this machine: only those can be taken.
fn is_ours(ip: IpAddr) -> bool {
    UdpSocket::bind((ip, 0)).is_ok()
}

/// The same, for the older addresses.
fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [first, second, third, _] = ip.octets();
    let is_shared = first == 100 && (64..128).contains(&second);
    let is_a_test = first == 198 && (18..20).contains(&second);
    let is_reserved = first == 0 || first >= 240 || [first, second, third] == [192, 0, 0];
    !(is_reserved
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || is_a_test
        || is_shared)
}

/// The same, for the newer addresses.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    // The Internet is 2000::/3, without the two parts that hold an older address, maybe a private one.
    let [first, second, ..] = ip.segments();
    let holds_v4 = first == 0x2002 || (first, second) == (0x2001, 0);
    first & 0xe000 == 0x2000 && !holds_v4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_is_public() {
        let is_public = |ip: &str| is_public(ip.parse().unwrap());
        for ip in ["1.1.1.1", "172.32.0.1", "2606:4700::1111"] {
            assert!(is_public(ip), "{ip}");
        }
        for ip in [
            "127.0.0.1",
            "0.0.0.0",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::127.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "fec0::1",
            "198.18.0.1",
            "192.0.0.8",
            "240.0.0.1",
            "255.255.255.255",
        ] {
            assert!(!is_public(ip), "{ip}");
        }
    }
}
