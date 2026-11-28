//! Verified TLS and bounded CONNECT. Proxy credentials never enter origin headers.
use crate::{Error, Profile, Result};
use http::Uri;
use hyper_util::client::proxy::matcher::Matcher;
use rama_boring::{
    ssl::{SslConnector, SslMethod},
    x509::X509,
};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use tokio::io::{AsyncRead, AsyncWrite};

const DNS_CACHE_TTL: Duration = Duration::from_secs(30);
const DNS_CACHE_MAX_ENTRIES: usize = 512;
const DNS_CACHE_MAX_IPS_PER_HOST: usize = 16;

struct DnsCacheEntry {
    ips: Vec<IpAddr>,
    expires_at: Instant,
}

#[derive(Default)]
struct DnsCache {
    entries: Mutex<HashMap<String, DnsCacheEntry>>,
}

impl DnsCache {
    fn get(&self, key: &str, now: Instant) -> Option<Vec<IpAddr>> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = entries.get(key) else {
            return None;
        };
        if now < entry.expires_at {
            Some(entry.ips.clone())
        } else {
            entries.remove(key);
            None
        }
    }

    fn insert(&self, key: String, ips: Vec<IpAddr>, now: Instant) {
        if ips.is_empty() {
            return;
        }
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if !entries.contains_key(&key) && entries.len() >= DNS_CACHE_MAX_ENTRIES {
            entries.retain(|_, entry| now < entry.expires_at);
            if entries.len() >= DNS_CACHE_MAX_ENTRIES {
                if let Some(oldest_key) = entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.expires_at)
                    .map(|(k, _)| k.clone())
                {
                    entries.remove(&oldest_key);
                }
            }
        }
        entries.insert(
            key,
            DnsCacheEntry {
                ips,
                expires_at: now + DNS_CACHE_TTL,
            },
        );
    }

    fn invalidate(&self, key: &str) {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.remove(key);
    }
}

static DNS_CACHE: LazyLock<DnsCache> = LazyLock::new(DnsCache::default);

fn bypass_dns_cache(host: &str) -> bool {
    host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || host
            .as_bytes()
            .len()
            .checked_sub(b".localhost".len())
            .is_some_and(|idx| host.as_bytes()[idx..].eq_ignore_ascii_case(b".localhost"))
}

async fn connect_tcp(host: &str, port: u16) -> Result<tokio::net::TcpStream> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return tokio::net::TcpStream::connect(SocketAddr::new(ip, port))
            .await
            .map_err(|_| Error::Network);
    }
    if bypass_dns_cache(host) {
        return tokio::net::TcpStream::connect((host, port))
            .await
            .map_err(|_| Error::Network);
    }
    let key = host.to_ascii_lowercase();
    if let Some(cached_ips) = DNS_CACHE.get(&key, Instant::now()) {
        let addrs: Vec<SocketAddr> = cached_ips
            .iter()
            .map(|&ip| SocketAddr::new(ip, port))
            .collect();
        if let Ok(stream) = tokio::net::TcpStream::connect(addrs.as_slice()).await {
            return Ok(stream);
        }
        DNS_CACHE.invalidate(&key);
    }
    let resolved = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| Error::Network)?;
    let mut ips = Vec::new();
    for addr in resolved {
        let ip = addr.ip();
        if !ips.contains(&ip) {
            ips.push(ip);
            if ips.len() >= DNS_CACHE_MAX_IPS_PER_HOST {
                break;
            }
        }
    }
    if ips.is_empty() {
        return Err(Error::Network);
    }
    let addrs: Vec<SocketAddr> = ips.iter().map(|&ip| SocketAddr::new(ip, port)).collect();
    DNS_CACHE.insert(key.clone(), ips, Instant::now());
    match tokio::net::TcpStream::connect(addrs.as_slice()).await {
        Ok(stream) => Ok(stream),
        Err(_) => {
            DNS_CACHE.invalidate(&key);
            Err(Error::Network)
        }
    }
}

pub(crate) trait Socket: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Socket for T {}
pub(crate) type Io = Box<dyn Socket>;

pub(crate) fn connector(extra_ca: Option<&Path>, profile: Profile) -> Result<SslConnector> {
    let mut builder = SslConnector::builder(SslMethod::tls_client()).map_err(|_| Error::Trust)?;
    let roots = rustls_native_certs::load_native_certs();
    if roots.certs.is_empty() {
        return Err(Error::Trust);
    }
    for cert in roots.certs {
        let cert = X509::from_der(cert.as_ref()).map_err(|_| Error::Trust)?;
        builder
            .cert_store_mut()
            .add_cert(cert)
            .map_err(|_| Error::Trust)?;
    }
    if let Some(path) = extra_ca {
        let metadata = std::fs::metadata(path).map_err(|_| Error::Trust)?;
        if metadata.len() > 1024 * 1024 {
            return Err(Error::Trust);
        }
        let bytes = std::fs::read(path).map_err(|_| Error::Trust)?;
        let certs = X509::stack_from_pem(&bytes).map_err(|_| Error::Trust)?;
        if certs.is_empty() {
            return Err(Error::Trust);
        }
        for cert in certs {
            builder
                .cert_store_mut()
                .add_cert(cert)
                .map_err(|_| Error::Trust)?;
        }
    }
    profile.context(&mut builder).map_err(|_| Error::Trust)?;
    Ok(builder.build())
}

pub(crate) async fn connect(
    target: &Uri,
    tls: &SslConnector,
    proxies: &Matcher,
    profile: Profile,
) -> Result<(Io, bool)> {
    let proxy = proxies.intercept(target);
    let endpoint = proxy.as_ref().map_or(target, |p| p.uri());
    let scheme = endpoint.scheme_str().ok_or(Error::Target)?;
    let default_port = match scheme {
        "http" => 80,
        "https" => 443,
        "socks5" | "socks5h" if proxy.is_some() => 1080,
        _ => return Err(Error::UnsupportedProxy),
    };
    // HTTP forward proxies need absolute-form, which this origin transport does not emit.
    if target.scheme_str() == Some("http") && proxy.is_some() && matches!(scheme, "http" | "https")
    {
        return Err(Error::UnsupportedProxy);
    }
    let host = endpoint
        .host()
        .ok_or(Error::Target)?
        .trim_matches(['[', ']']);
    let tcp = connect_tcp(host, endpoint.port_u16().unwrap_or(default_port)).await?;
    tcp.set_nodelay(true).map_err(|_| Error::Network)?;
    let mut io: Io = Box::new(tcp);
    if let Some(proxy) = proxy.as_ref() {
        if scheme == "https" {
            // Verify the proxy independently before the inner origin TLS handshake.
            io = tls_stream(io, tls, host, profile).await?.0;
        }
        match scheme {
            "http" | "https" => crate::proxy::connect(&mut io, target, proxy.basic_auth()).await?,
            "socks5" | "socks5h" => crate::proxy::socks5(&mut io, target, proxy.raw_auth()).await?,
            _ => return Err(Error::UnsupportedProxy),
        }
    }
    if target.scheme_str() == Some("http") {
        return Ok((io, false));
    }
    tls_stream(io, tls, target.host().ok_or(Error::Target)?, profile).await
}

async fn tls_stream(
    io: Io,
    tls: &SslConnector,
    host: &str,
    profile: Profile,
) -> Result<(Io, bool)> {
    let mut ssl = tls
        .configure()
        .and_then(|c| c.into_ssl(Some(host.trim_matches(['[', ']']))))
        .map_err(|_| Error::Trust)?;
    profile.connection(&mut ssl).map_err(|_| Error::Trust)?;
    let stream = rama_boring_tokio::SslStreamBuilder::new(ssl, io)
        .connect()
        .await
        .map_err(|_| Error::Network)?;
    let h2 = stream.ssl().selected_alpn_protocol() == Some(b"h2");
    Ok((Box::new(stream), h2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn dns_cache_skips_localhost_and_respects_ttl_and_max_capacity() {
        assert!(bypass_dns_cache("localhost"));
        assert!(bypass_dns_cache("LOCALHOST"));
        assert!(bypass_dns_cache("api.localhost"));
        assert!(!bypass_dns_cache("api.openai.com"));
        assert!("127.0.0.1".parse::<IpAddr>().is_ok());
        assert!("::1".parse::<IpAddr>().is_ok());

        let cache = DnsCache::default();
        let base = Instant::now();
        let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10));
        cache.insert("api.example.com".to_string(), vec![ip], base);
        assert_eq!(
            cache.get("api.example.com", base + Duration::from_secs(29)),
            Some(vec![ip])
        );
        assert_eq!(
            cache.get("api.example.com", base + Duration::from_secs(30)),
            None
        );

        for i in 0..(DNS_CACHE_MAX_ENTRIES + 16) {
            cache.insert(
                format!("host-{i}.example.com"),
                vec![ip],
                base + Duration::from_millis(i as u64),
            );
        }
        assert_eq!(cache.entries.lock().unwrap().len(), DNS_CACHE_MAX_ENTRIES);
        assert!(cache
            .get("host-0.example.com", base + Duration::from_secs(1))
            .is_none());
        assert!(cache
            .get(
                &format!("host-{}.example.com", DNS_CACHE_MAX_ENTRIES + 15),
                base + Duration::from_secs(1),
            )
            .is_some());
    }
}
