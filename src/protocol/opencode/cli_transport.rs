//! OpenCode CLI transport: the Bun runtime's BoringSSL ClientHello (17 suites, X25519MLKEM768,
//! OCSP/SCT, ALPN `http/1.1` only) as a request-local emulation. A dedicated group partitions the
//! pool from browser emulations; certificate verification and proxy policy stay client-owned.
use rquest::{Emulation, Group, RequestBuilder};

pub const GROUP: &str = "opencode-cli-bun";

fn emulation() -> Emulation {
    Emulation::builder()
        .tls_options(crate::http_client::bun_cli_tls_options())
        .build(Group::new(GROUP))
}

/// Apply the transport identity and the Bun header order to an already framed request.
pub fn apply(builder: RequestBuilder, order: rquest::header::OrigHeaderMap) -> RequestBuilder {
    builder
        .emulation(emulation())
        .orig_headers(order)
        .default_headers(false)
        .redirect(rquest::redirect::Policy::none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rquest::tls::AlpnProtocol;

    #[test]
    fn opencode_transport_is_bun_http1_without_browser_headers() {
        let profile = emulation();
        assert!(profile.headers.is_empty());
        let tls = profile.tls_options.unwrap();
        assert_eq!(
            tls.alpn_protocols.as_deref(),
            Some(&[AlpnProtocol::HTTP1][..])
        );
        assert_eq!(
            tls.curves_list.as_deref(),
            Some("X25519MLKEM768:X25519:P-256:P-384")
        );
        assert!(tls.enable_ocsp_stapling && tls.enable_signed_cert_timestamps);
        assert!(!tls.enable_ech_grease && tls.alps_protocols.is_none());
    }
}
