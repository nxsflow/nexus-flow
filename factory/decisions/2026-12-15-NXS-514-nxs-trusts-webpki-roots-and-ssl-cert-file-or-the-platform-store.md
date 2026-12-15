# 2026-12-15 · NXS-514 · nxs trusts webpki-roots and SSL_CERT_FILE or the platform store

- Decided by: coder on NXS-514
- Why: a proxy that re-terminates TLS presents certificates of its own CA, which a cloud session names in `SSL_CERT_FILE`; `nxs` adds what `rustls-native-certs` loads (`SSL_CERT_FILE` and `SSL_CERT_DIR` where set, the platform's store otherwise, as OpenSSL reads them) to webpki-roots, on rustls with ring, and every version is one Cargo.lock already resolved
- Instead of: reading `SSL_CERT_FILE` and the platform's store both, which `rustls-native-certs` does not offer and OpenSSL-based tools do not do either
- Topics: manufaktio, self-update, network, tls
