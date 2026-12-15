//! Test-only loopback catalog client construction for product-scoped directories.
use super::CatalogProvider;

pub(super) fn test_target(kind: CatalogProvider) -> Option<(rquest::Client, String)> {
    let origin = match kind {
        CatalogProvider::WorkBuddy(_) => crate::protocol::workbuddy::login::ORIGIN
            .try_with(Clone::clone)
            .ok(),
        CatalogProvider::CommandCode => crate::protocol::commandcode::test_support::test_origin(),
        CatalogProvider::SenseNova => crate::protocol::sensenova::test_support::test_origin(),
        CatalogProvider::AmdRadeon => crate::protocol::amd_radeon::test_support::test_origin(),
        CatalogProvider::Agnes => crate::protocol::agnes::test_support::test_origin(),
        CatalogProvider::OpenCodeMetered | CatalogProvider::OpenCodeGo => {
            crate::protocol::opencode::test_support::test_origin()
        }
        _ => return None,
    }
    .expect("Product catalog requires loopback scope");
    let url = url::Url::parse(&origin).expect("test origin");
    assert_eq!(url.scheme(), "http");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    let client = rquest::Client::builder()
        .no_proxy()
        .redirect(rquest::redirect::Policy::none())
        .build()
        .unwrap();
    let path = url::Url::parse(kind.source()).unwrap().path().to_owned();
    Some((client, format!("{origin}{path}")))
}
