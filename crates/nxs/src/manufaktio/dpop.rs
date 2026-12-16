//! The key a session's device-code sign-in is bound to (RFC 0012, "Long-running sessions";
//! NXS-539): an ES256 key pair the session draws on `nxs sign-in --device`, and the DPoP proofs
//! (RFC 9449) it signs for the broker's token endpoint. The broker binds the grant's refresh
//! token to the key's thumbprint (RFC 7638), so a refresh token without the key is worth nothing.
//!
//! The private key is kept as PKCS#8, base64 in `sign-in.key` ([`super::session`]); it never
//! leaves the session's folder.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::json;
use sha2::{Digest, Sha256};

/// Why a key could not be drawn, read or used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyError(pub String);

impl std::fmt::Display for KeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A session's DPoP key.
pub struct DpopKey {
    pair: EcdsaKeyPair,
    pkcs8: Vec<u8>,
}

impl DpopKey {
    /// A new key pair.
    pub fn generate() -> Result<DpopKey, KeyError> {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
            .map_err(|_| KeyError("no key pair could be drawn".to_owned()))?;
        Self::from_pkcs8(pkcs8.as_ref())
    }

    /// The key `text` holds, as [`DpopKey::to_text`] wrote it.
    pub fn from_text(text: &str) -> Result<DpopKey, KeyError> {
        let pkcs8 = STANDARD
            .decode(text.trim())
            .map_err(|_| KeyError("it is not base64".to_owned()))?;
        Self::from_pkcs8(&pkcs8)
    }

    fn from_pkcs8(pkcs8: &[u8]) -> Result<DpopKey, KeyError> {
        let pair = EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            pkcs8,
            &SystemRandom::new(),
        )
        .map_err(|e| KeyError(format!("it is not a P-256 key ({e})")))?;
        Ok(DpopKey {
            pair,
            pkcs8: pkcs8.to_vec(),
        })
    }

    /// The private key as the text `sign-in.key` holds: PKCS#8, base64.
    pub fn to_text(&self) -> String {
        STANDARD.encode(&self.pkcs8)
    }

    /// The public key's `x` and `y`, base64url.
    fn coordinates(&self) -> (String, String) {
        let point = self.pair.public_key().as_ref();
        (
            URL_SAFE_NO_PAD.encode(&point[1..33]),
            URL_SAFE_NO_PAD.encode(&point[33..65]),
        )
    }

    /// The public key's JWK thumbprint (RFC 7638), the `jkt` the broker binds the grant to.
    pub fn thumbprint(&self) -> String {
        let (x, y) = self.coordinates();
        let canonical = format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#);
        URL_SAFE_NO_PAD.encode(Sha256::digest(canonical.as_bytes()))
    }

    /// A proof for `htm` to `htu` at `iat`, seconds since the Unix epoch (RFC 9449, 4.2): a JWT
    /// with `typ: dpop+jwt`, `alg: ES256` and the public key as `jwk`, and a fresh `jti`.
    pub fn proof(&self, htm: &str, htu: &str, iat: u64) -> Result<String, KeyError> {
        let rng = SystemRandom::new();
        let mut jti = [0u8; 16];
        rng.fill(&mut jti)
            .map_err(|_| KeyError("no jti could be drawn".to_owned()))?;
        let (x, y) = self.coordinates();
        let header = json!({
            "typ": "dpop+jwt",
            "alg": "ES256",
            "jwk": {"kty": "EC", "crv": "P-256", "x": x, "y": y},
        });
        let claims = json!({
            "jti": URL_SAFE_NO_PAD.encode(jti),
            "htm": htm,
            "htu": htu,
            "iat": iat,
        });
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = self
            .pair
            .sign(&rng, input.as_bytes())
            .map_err(|_| KeyError("the proof could not be signed".to_owned()))?;
        Ok(format!(
            "{input}.{}",
            URL_SAFE_NO_PAD.encode(signature.as_ref())
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};

    #[test]
    fn a_key_reads_back_from_its_text_with_the_same_thumbprint() {
        let key = DpopKey::generate().unwrap();
        let again = DpopKey::from_text(&key.to_text()).unwrap();
        assert_eq!(again.thumbprint(), key.thumbprint());
        assert_ne!(DpopKey::generate().unwrap().thumbprint(), key.thumbprint());
        assert!(DpopKey::from_text("not a key").is_err());
    }

    #[test]
    fn a_proof_is_an_es256_dpop_jwt_its_header_key_verifies() {
        let key = DpopKey::generate().unwrap();
        let proof = key
            .proof("POST", "https://id.example/oidc/token", 42)
            .unwrap();
        let parts: Vec<&str> = proof.split('.').collect();
        assert_eq!(parts.len(), 3);
        let decode = |part: &str| -> serde_json::Value {
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
        };
        let (header, claims) = (decode(parts[0]), decode(parts[1]));
        assert_eq!(header["typ"], "dpop+jwt");
        assert_eq!(header["alg"], "ES256");
        assert!(
            header["jwk"].get("d").is_none(),
            "the private key is in the proof"
        );
        assert_eq!(claims["htm"], "POST");
        assert_eq!(claims["htu"], "https://id.example/oidc/token");
        assert_eq!(claims["iat"], 42);
        let second = key
            .proof("POST", "https://id.example/oidc/token", 42)
            .unwrap();
        assert_ne!(
            decode(second.split('.').nth(1).unwrap())["jti"],
            claims["jti"]
        );
        let x = URL_SAFE_NO_PAD
            .decode(header["jwk"]["x"].as_str().unwrap())
            .unwrap();
        let y = URL_SAFE_NO_PAD
            .decode(header["jwk"]["y"].as_str().unwrap())
            .unwrap();
        let point = [&[4u8][..], &x, &y].concat();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
            .verify(
                format!("{}.{}", parts[0], parts[1]).as_bytes(),
                &URL_SAFE_NO_PAD.decode(parts[2]).unwrap(),
            )
            .expect("the signature verifies");
    }
}
