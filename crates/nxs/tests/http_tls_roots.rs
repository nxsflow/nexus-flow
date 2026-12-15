//! NXS-514: `nxs` trusts the certificates `SSL_CERT_FILE` names, besides webpki-roots, so a proxy
//! that re-terminates TLS with its own CA, as a Claude Code cloud session's does, is trusted.
//!
//! The CA in `fixtures/nxs-514-test-ca.pem` is a certificate alone, made for this test; its key
//! was thrown away.

use std::path::Path;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::CertificateDer;

#[test]
fn the_roots_hold_ssl_cert_file_and_webpki_roots() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nxs-514-test-ca.pem");
    std::env::remove_var("SSL_CERT_DIR");
    std::env::set_var("SSL_CERT_FILE", &file);

    let mut ca = rustls::RootCertStore::empty();
    ca.add(CertificateDer::from_pem_file(&file).expect("the fixture CA"))
        .expect("a CA rustls takes");
    let roots = nxs::http::tls_roots();

    assert!(
        roots.roots.contains(&ca.roots[0]),
        "the CA in SSL_CERT_FILE is not among the {} roots",
        roots.len()
    );
    assert!(
        roots.len() > 100,
        "webpki-roots are missing: {}",
        roots.len()
    );
}
