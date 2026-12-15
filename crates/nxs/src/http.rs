//! The HTTP client of every call `nxs` makes to manufakt.io, its sign-in broker and the release
//! origin (NXS-514). It goes through the proxy the environment names, as a Claude Code cloud
//! session needs: there every connection out goes through the CONNECT proxy in `HTTPS_PROXY`, and
//! no name resolves directly.
//!
//! - **The proxy.** An `https` URL goes through `HTTPS_PROXY` (or `https_proxy`, then `ALL_PROXY`
//!   or `all_proxy`), an `http` URL through `HTTP_PROXY` (or `http_proxy`, then the same two). A
//!   host that `NO_PROXY` (or `no_proxy`) names is reached directly: an entry is `*`, a host name
//!   that also covers its subdomains (with or without a leading `.` or `*.`), an IP address, or a
//!   network in CIDR notation. A loopback host is always reached directly.
//! - **Trust.** webpki-roots, and the certificates of `SSL_CERT_FILE` or the platform's store
//!   ([`tls_roots`]), so a proxy that re-terminates TLS with its own CA is trusted.
//! - **Timeouts.** Finite ones, so a hung origin never wedges `nxs`.
//!
//! The environment is read once per process, by the first call.

use std::net::IpAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// How long a connection may take to open.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a whole request may take.
const TIMEOUT: Duration = Duration::from_secs(60);

/// The client `nxs` shares for every call, built from the environment by the first one.
pub fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(Client::from_env)
}

/// An agent for direct connections, and one for each scheme the environment names a proxy for.
pub struct Client {
    direct: ureq::Agent,
    https: Option<ureq::Agent>,
    http: Option<ureq::Agent>,
    no_proxy: NoProxy,
}

impl Client {
    /// The client the process's environment describes.
    pub fn from_env() -> Client {
        let var = |names: &[&str]| {
            names
                .iter()
                .filter_map(|name| std::env::var(name).ok())
                .map(|value| value.trim().to_owned())
                .find(|value| !value.is_empty())
        };
        let tls = tls_config();
        let proxied = |names: &[&str]| {
            var(names)
                .and_then(|value| ureq::Proxy::new(value).ok())
                .map(|proxy| builder(&tls).proxy(proxy).build())
        };
        Client {
            direct: builder(&tls).build(),
            https: proxied(&["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]),
            http: proxied(&["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]),
            no_proxy: NoProxy::parse(&var(&["NO_PROXY", "no_proxy"]).unwrap_or_default()),
        }
    }

    /// The agent that reaches `url`: through the proxy of its scheme, unless its host is exempt.
    pub fn agent_for(&self, url: &str) -> &ureq::Agent {
        let Ok(parsed) = url::Url::parse(url) else {
            return &self.direct;
        };
        let proxied = match parsed.scheme() {
            "https" => self.https.as_ref(),
            "http" => self.http.as_ref(),
            _ => None,
        };
        match (proxied, parsed.host()) {
            (Some(agent), Some(host)) if !self.no_proxy.exempts(&host) => agent,
            _ => &self.direct,
        }
    }

    /// A `GET` of `url`.
    pub fn get(&self, url: &str) -> ureq::Request {
        self.agent_for(url).get(url)
    }

    /// A `POST` to `url`.
    pub fn post(&self, url: &str) -> ureq::Request {
        self.agent_for(url).post(url)
    }
}

/// The certificates `nxs` trusts: webpki-roots, and those `rustls-native-certs` loads, which are
/// the ones in `SSL_CERT_FILE` and `SSL_CERT_DIR` where either is set, and the platform's store
/// otherwise. A certificate that cannot be read or that rustls refuses is left out.
pub fn tls_roots() -> rustls::RootCertStore {
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    roots
}

/// The TLS configuration of every agent: rustls on ring, TLS 1.2 and 1.3, with [`tls_roots`].
fn tls_config() -> Arc<rustls::ClientConfig> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS12, &rustls::version::TLS13])
        .expect("ring's provider supports TLS 1.2 and 1.3")
        .with_root_certificates(tls_roots())
        .with_no_client_auth();
    Arc::new(config)
}

/// An agent with `nxs`'s timeouts and `tls`.
fn builder(tls: &Arc<rustls::ClientConfig>) -> ureq::AgentBuilder {
    ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout(TIMEOUT)
        .tls_config(Arc::clone(tls))
}

/// The hosts `NO_PROXY` exempts from the proxy.
#[derive(Debug, Default)]
struct NoProxy {
    everything: bool,
    names: Vec<String>,
    addresses: Vec<(IpAddr, u8)>,
}

impl NoProxy {
    /// `value`'s entries, separated by commas or white space.
    fn parse(value: &str) -> NoProxy {
        let mut no_proxy = NoProxy::default();
        for entry in value
            .split(|c: char| c == ',' || c.is_whitespace())
            .map(str::trim)
            .filter(|e| !e.is_empty())
        {
            if entry == "*" {
                no_proxy.everything = true;
            } else if let Some(network) = network(entry) {
                no_proxy.addresses.push(network);
            } else {
                let name = entry.trim_start_matches("*.").trim_start_matches('.');
                no_proxy.names.push(name.to_ascii_lowercase());
            }
        }
        no_proxy
    }

    /// Whether `host` is reached without the proxy.
    fn exempts(&self, host: &url::Host<&str>) -> bool {
        if self.everything {
            return true;
        }
        let address = match host {
            url::Host::Domain(name) => {
                let name = name.to_ascii_lowercase();
                return name == "localhost"
                    || self.names.iter().any(|entry| {
                        name == *entry
                            || name
                                .strip_suffix(entry.as_str())
                                .is_some_and(|rest| rest.ends_with('.'))
                    });
            }
            url::Host::Ipv4(ip) => IpAddr::V4(*ip),
            url::Host::Ipv6(ip) => IpAddr::V6(*ip),
        };
        address.is_loopback()
            || self
                .addresses
                .iter()
                .any(|(network, bits)| contains(*network, *bits, address))
    }
}

/// `entry` as an address and its prefix length: `10.0.0.0/8`, `::1`, `[::1]`.
fn network(entry: &str) -> Option<(IpAddr, u8)> {
    let (address, bits) = match entry.split_once('/') {
        Some((address, bits)) => (address, Some(bits.parse::<u8>().ok()?)),
        None => (entry, None),
    };
    let address: IpAddr = address
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .ok()?;
    let most = if address.is_ipv4() { 32 } else { 128 };
    let bits = bits.unwrap_or(most);
    (bits <= most).then_some((address, bits))
}

/// Whether the network `network/bits` holds `address`.
fn contains(network: IpAddr, bits: u8, address: IpAddr) -> bool {
    let prefix = |a: u128, b: u128, width: u32| {
        let shift = width - u32::from(bits);
        shift >= width || (a >> shift) == (b >> shift)
    };
    match (network, address) {
        (IpAddr::V4(n), IpAddr::V4(a)) => prefix(u32::from(n).into(), u32::from(a).into(), 32),
        (IpAddr::V6(n), IpAddr::V6(a)) => prefix(n.into(), a.into(), 128),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exempt(no_proxy: &str, url: &str) -> bool {
        let url = url::Url::parse(url).unwrap();
        NoProxy::parse(no_proxy).exempts(&url.host().unwrap())
    }

    #[test]
    fn no_proxy_names_a_host_and_its_subdomains() {
        assert!(exempt("example.com", "https://example.com/"));
        assert!(exempt("example.com", "https://id.example.com/"));
        assert!(exempt(".example.com", "https://id.example.com/"));
        assert!(exempt("*.example.com", "https://id.example.com/"));
        assert!(!exempt("example.com", "https://badexample.com/"));
        assert!(!exempt("example.com", "https://example.com.evil/"));
        assert!(exempt("a.test, EXAMPLE.com", "https://Example.com/"));
    }

    #[test]
    fn no_proxy_names_addresses_and_networks() {
        assert!(exempt("10.0.0.0/8", "https://10.1.2.3/"));
        assert!(!exempt("10.0.0.0/8", "https://11.1.2.3/"));
        assert!(exempt("192.168.1.5", "https://192.168.1.5/"));
        assert!(exempt("fd00::/8", "https://[fd12::1]/"));
        assert!(exempt("0.0.0.0/0", "https://8.8.8.8/"));
        assert!(!exempt("::/0", "https://8.8.8.8/"));
    }

    #[test]
    fn a_star_exempts_everything_and_loopback_is_always_direct() {
        assert!(exempt("*", "https://id.nxsflow.com/"));
        assert!(exempt("", "http://127.0.0.1:8080/"));
        assert!(exempt("", "http://[::1]:8080/"));
        assert!(exempt("", "http://localhost:8080/"));
        assert!(!exempt("", "https://id.nxsflow.com/"));
    }
}
