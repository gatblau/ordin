//! Which addresses a source may have (TKN-BD-3): an owner names them from their own computer, so none may
//! lead back to the server itself.

use std::net::{IpAddr, SocketAddr};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use url::Url;

fn own(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_link_local() || v4.is_unspecified(),
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().is_some_and(|v4| own(IpAddr::V4(v4)))
        }
    }
}

/// `https`, a host, and nothing that names a person or a part of a page. A character that two readers of
/// an address may read differently is refused: `https://a.example\@b.example/` is at a.example to this
/// parser and at b.example to the Git library.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-19
pub(crate) fn parse(raw: &str) -> Option<Url> {
    let ambiguous = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '@');
    if raw.chars().count() > 2_048 || raw.contains(ambiguous) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let plain = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    let named = match url.host()? {
        url::Host::Domain(name) => !name.is_empty(),
        url::Host::Ipv4(ip) => !own(IpAddr::V4(ip)),
        url::Host::Ipv6(ip) => !own(IpAddr::V6(ip)),
    };
    (plain && named).then_some(url)
}

/// False when the name leads to this computer. A name that does not resolve is not refused: the source is
/// then unreachable.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-3
pub(crate) async fn leads_outside(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let port = url.port_or_known_default().unwrap_or(443);
    match tokio::net::lookup_host((host.trim_matches(['[', ']']), port)).await {
        Ok(mut found) => !found.any(|a| own(a.ip())),
        Err(_) => true,
    }
}

/// The name resolution of the HTTP client: an address of this computer is as good as none.
pub(crate) struct OutsideOnly;

impl Resolve for OutsideOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|a| !own(a.ip()))
                .collect();
            if found.is_empty() {
                return Err("no outside address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_addresses_that_lead_elsewhere_are_taken() {
        assert!(parse("https://github.com/acme/docs.git").is_some());
        assert!(parse("https://192.168.1.4/acme/docs.git").is_some());
        for refused in [
            "http://github.com/acme/docs.git",
            "file:///etc",
            "ssh://git@github.com/acme/docs.git",
            "https://token@github.com/acme/docs.git",
            "https://github.com/acme/docs.git?x=1",
            r"https://github.com\@elsewhere.example/acme/docs.git",
            r"https://github.com\@127.0.0.1/acme/docs.git",
            "https://github.com/acme/@docs.git",
            "https://github.com/acme/do\tcs.git",
            " https://github.com/acme/docs.git",
            "https://127.0.0.1/repo.git",
            "https://[::1]/repo.git",
            "https://[::ffff:127.0.0.1]/repo.git",
            "https://169.254.169.254/latest",
            "https://0.0.0.0/repo.git",
            "not an address",
        ] {
            assert!(parse(refused).is_none(), "{refused}");
        }
    }

    #[tokio::test]
    async fn a_name_of_this_computer_is_refused() {
        let url = parse("https://localhost/repo.git").expect("a plain address");
        assert!(!leads_outside(&url).await);
    }
}
