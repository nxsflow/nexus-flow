//! Which manufakt.io stages a build offers (RFC 0012, "Which endpoints a build offers"): a version
//! with `-alpha.N` or `-beta.N` is the alpha or beta ring and offers `staging`, a version without a
//! pre-release is stable and offers `prod`. A build from source carries the workspace version
//! without a pre-release, so the version alone would count it as stable: a released build carries
//! a mark that `cargo xtask set-version` leaves for the build script (`NXS_RELEASED`), and a build
//! without it offers both stages.

/// The stages a build at `version` offers, in the menu's order; `released` when it carries the
/// release mark.
pub fn offered(version: &str, released: bool) -> Vec<&'static str> {
    if !released {
        return vec!["staging", "prod"];
    }
    match version.split_once('-') {
        Some((_, pre)) if pre.starts_with("alpha.") || pre.starts_with("beta.") => vec!["staging"],
        _ => vec!["prod"],
    }
}

/// The stages this build offers.
pub fn of_build() -> Vec<&'static str> {
    offered(
        env!("CARGO_PKG_VERSION"),
        option_env!("NXS_RELEASED").is_some_and(|mark| !mark.is_empty()),
    )
}
