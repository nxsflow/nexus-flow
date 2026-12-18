//! The hand-off to `nxs` (NXS-564; RFC 0012, "The browser joins", "The request to the loopback"):
//!
//! ```ts
//! engine.handOver({ port, state, mac }): Promise<HandOverAnswer>
//! ```
//!
//! It signs the database's invitation for the loopback, and sends it as the body of `POST
//! http://127.0.0.1:<port>/pair`, `text/plain;charset=UTF-8`, with `credentials: "omit"` and
//! `targetAddressSpace: "loopback"`, from the worker, whose origin is the page's. It resolves
//! with the loopback's answer once the pairing ended, and rejects with `loopback-blocked` when the
//! browser blocked the request or the person denied the permission, so the page takes the
//! fallback's new tab. Where the browser knows the permission `loopback-network`, it reads it
//! first, so a denied permission rejects at once, before anything is sent. `mac` is used for the
//! signature only, and kept nowhere.

use std::rc::Rc;

use js_sys::{Function, Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{future_to_promise, JsFuture};

use super::{field, js, rejected, BrowserEngine};
use crate::{hand_over_message, loopback_blocked, loopback_url, other, HandOverAnswer};

#[wasm_bindgen(typescript_custom_section)]
const HAND_OVER_TYPES: &str = r#"
/** The options of `handOver`: the run's values from the connect URL's fragment (NXS-564). */
export interface HandOverOptions {
  /** The loopback's port. */
  port: number;
  /** The run's state. */
  state: string;
  /** The run's key, base64url; used for the signature only, and kept nowhere. */
  mac: string;
}

/** The loopback's answer to the hand-off, once the pairing ended. */
export interface HandOverAnswer {
  /** 200 when nxs paired the browser, 400 when it refused the message, 502 when the pairing failed. */
  status: number;
  /** What happened, for a person. */
  text: string;
}
"#;

/// The global object of the worker or the page.
fn global() -> JsValue {
    js_sys::global().into()
}

/// `target[name]` as a function, called on `target` with `args`, as a promise.
async fn call(target: &JsValue, name: &str, args: &[&JsValue]) -> Result<JsValue, JsValue> {
    let method: Function = Reflect::get(target, &JsValue::from_str(name))?.dyn_into()?;
    let returned = match args {
        [] => method.call0(target)?,
        [a] => method.call1(target, a)?,
        [a, b] => method.call2(target, a, b)?,
        _ => return Err(JsValue::from_str("too many arguments")),
    };
    JsFuture::from(Promise::resolve(&returned)).await
}

/// Whether the browser knows the permission `loopback-network` and denies it to this site. A
/// browser that does not know it, or offers no permissions API, denies nothing here.
async fn denied() -> bool {
    let Ok(navigator) = Reflect::get(&global(), &JsValue::from_str("navigator")) else {
        return false;
    };
    let Ok(permissions) = Reflect::get(&navigator, &JsValue::from_str("permissions")) else {
        return false;
    };
    if permissions.is_undefined() || permissions.is_null() {
        return false;
    }
    let name = Object::new();
    let _ = Reflect::set(&name, &"name".into(), &"loopback-network".into());
    match call(&permissions, "query", &[&name]).await {
        Ok(status) => Reflect::get(&status, &JsValue::from_str("state"))
            .ok()
            .and_then(|state| state.as_string())
            .is_some_and(|state| state == "denied"),
        Err(_) => false,
    }
}

/// The port of `options`, a whole number from 1 to 65535.
fn port_of(options: &JsValue) -> Result<u16, JsValue> {
    field(options, "port")?
        .as_f64()
        .filter(|p| p.fract() == 0.0 && (1.0..=65535.0).contains(p))
        .map(|p| p as u16)
        .ok_or_else(|| rejected(other("port is no port of the loopback")))
}

/// A string field of `options`.
fn text_of(options: &JsValue, name: &str) -> Result<String, JsValue> {
    field(options, name)?
        .as_string()
        .ok_or_else(|| rejected(other(&format!("{name} is no string"))))
}

/// The request's options: a `POST` of `body` as plain text, with no credentials, to the loopback.
fn request(body: &str) -> Result<Object, JsValue> {
    let headers = Object::new();
    Reflect::set(
        &headers,
        &"Content-Type".into(),
        &"text/plain;charset=UTF-8".into(),
    )?;
    let init = Object::new();
    for (key, value) in [
        ("method", JsValue::from_str("POST")),
        ("body", JsValue::from_str(body)),
        ("headers", headers.into()),
        ("credentials", JsValue::from_str("omit")),
        ("cache", JsValue::from_str("no-store")),
        ("targetAddressSpace", JsValue::from_str("loopback")),
    ] {
        Reflect::set(&init, &key.into(), &value)?;
    }
    Ok(init)
}

#[wasm_bindgen]
impl BrowserEngine {
    /// Hands this database's invitation to `nxs` on the loopback, signed under the run's `mac`,
    /// and resolves with the loopback's answer once the pairing ended. Rejects with
    /// `loopback-blocked` when the browser blocked the request or the person denied the
    /// permission, and with `invalid` for a `mac` that is no key.
    #[wasm_bindgen(js_name = handOver, unchecked_return_type = "Promise<HandOverAnswer>")]
    pub fn hand_over(
        &self,
        #[wasm_bindgen(unchecked_param_type = "HandOverOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let port = port_of(&options)?;
            let state = text_of(&options, "state")?;
            let mac = text_of(&options, "mac")?;
            let body =
                hand_over_message(&state, &inner.invited.invitation, &mac).map_err(rejected)?;
            if denied().await {
                return Err(rejected(loopback_blocked(
                    "the browser denies this site access to apps on this device (loopback-network)",
                )));
            }
            let url = JsValue::from_str(&loopback_url(port));
            let response = call(&global(), "fetch", &[&url, &request(&body)?.into()])
                .await
                .map_err(|e| {
                    let why = Reflect::get(&e, &JsValue::from_str("message"))
                        .ok()
                        .and_then(|m| m.as_string())
                        .unwrap_or_else(|| "the request failed".to_owned());
                    rejected(loopback_blocked(&format!(
                        "the browser did not let the page reach nxs on the loopback: {why}"
                    )))
                })?;
            let status = Reflect::get(&response, &JsValue::from_str("status"))?
                .as_f64()
                .unwrap_or_default() as u16;
            let text = call(&response, "text", &[])
                .await?
                .as_string()
                .unwrap_or_default();
            Ok(js(&HandOverAnswer { status, text }))
        })
    }
}
