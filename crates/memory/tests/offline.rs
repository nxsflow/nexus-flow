//! The memory write path is offline (nexus-flow-6j6v.e0z6): nothing the `nexus-memory` library
//! links can reach the network. The behavioural half ran `nxm` over v1's binary and left with it
//! (NXS-194).

use std::path::Path;

/// The crates the `nexus-memory` LIBRARY links (its own manifest plus the workspace crates it
/// depends on). Their `[dependencies]` sections are what the write path can possibly reach.
const LINKED_MANIFESTS: &[&str] = &[
    "crates/memory/Cargo.toml",
    "crates/foundation/Cargo.toml",
    "crates/nxs-init/Cargo.toml",
    "crates/nxs-ui/Cargo.toml",
];

/// Crates that would mean the write path can talk to a model provider.
const NETWORK_CRATES: &[&str] = &[
    "reqwest",
    "ureq",
    "hyper",
    "curl",
    "isahc",
    "attohttpc",
    "surf",
    "tungstenite",
    "native-tls",
    "rustls",
    "openssl",
    "async-openai",
    "anthropic",
];

#[test]
fn nothing_the_memory_library_links_can_reach_the_network() {
    // The structural half of the offline promise. Asking a model at `remember` time would make an
    // everyday write non-deterministic (two runs, two orderings) AND require a provider — so the
    // engine deliberately links no HTTP client at all. This fails by name the moment one is added.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    for manifest in LINKED_MANIFESTS {
        let text = std::fs::read_to_string(root.join(manifest)).expect(manifest);
        // Only the real dependencies — a dev-dependency (the sync round-trip proof) is not linked
        // into the library and cannot be reached from `remember`.
        let deps = text
            .split("[dev-dependencies]")
            .next()
            .expect("a manifest has a body");
        for crate_name in NETWORK_CRATES {
            assert!(
                !deps.contains(&format!("\n{crate_name} "))
                    && !deps.contains(&format!("\n{crate_name}=")),
                "{manifest} depends on {crate_name}: the memory write path must stay offline"
            );
        }
    }
}
