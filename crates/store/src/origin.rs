//! The repository's origin in the space (RFC 0012, "The repository's origin in the space").

/// A repository's origin, as the space keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub host: String,
    pub org: String,
    pub repo: String,
}

impl Origin {
    pub fn parse(_url: &str) -> Option<Origin> {
        None
    }

    pub fn key(&self) -> String {
        String::new()
    }
}
