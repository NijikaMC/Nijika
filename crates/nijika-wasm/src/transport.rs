//! Fetch transport shared by browser and Node's standards-compatible Fetch globals.
use std::{cell::Cell, rc::Rc, time::Duration};

use futures::channel::oneshot;
use nijika_core::{NijikaError, Result, Transport, resolver::HttpResponse};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Request, RequestCredentials, RequestInit, RequestMode, RequestRedirect,
    Response,
};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = globalThis, catch, js_name = fetch)]
    fn fetch(request: &Request) -> std::result::Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = globalThis, catch, js_name = setTimeout)]
    fn set_timeout(
        callback: &js_sys::Function,
        milliseconds: i32,
    ) -> std::result::Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = globalThis, js_name = clearTimeout)]
    fn clear_timeout(handle: &JsValue);
}

/// Owns both callback and timer; dropping a pending future cancels its deadline.
struct Timer {
    handle: JsValue,
    _callback: Closure<dyn FnMut()>,
}
impl Timer {
    fn new(milliseconds: i32, callback: impl FnMut() + 'static) -> Result<Self> {
        let callback = Closure::wrap(Box::new(callback) as Box<dyn FnMut()>);
        let handle = set_timeout(callback.as_ref().unchecked_ref(), milliseconds)
            .map_err(|_| NijikaError::Network)?;
        Ok(Self {
            handle,
            _callback: callback,
        })
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        clear_timeout(&self.handle);
    }
}

/// An AbortController outlives BOTH Fetch and body consumption, and aborts on cancellation.
struct Deadline {
    controller: AbortController,
    expired: Rc<Cell<bool>>,
    _timer: Timer,
}
impl Deadline {
    fn new(timeout: Duration) -> Result<Self> {
        let controller = AbortController::new().map_err(|_| NijikaError::Network)?;
        let expired = Rc::new(Cell::new(false));
        let timer_controller = controller.clone();
        let timer_expired = expired.clone();
        let timer = Timer::new(
            timeout.as_millis().min(i32::MAX as u128) as i32,
            move || {
                timer_expired.set(true);
                timer_controller.abort();
            },
        )?;
        Ok(Self {
            controller,
            expired,
            _timer: timer,
        })
    }
    fn error(&self) -> NijikaError {
        if self.expired.get() {
            NijikaError::Timeout
        } else {
            NijikaError::Network
        }
    }
}
impl Drop for Deadline {
    fn drop(&mut self) {
        self.controller.abort();
    }
}

/// Does not implement a second retry loop or memory cache; Resolver and HTTP own those.
#[derive(Debug, Clone, Copy, Default)]
pub struct FetchTransport;
impl Transport for FetchTransport {
    async fn get(&self, url: &str, timeout: Duration) -> Result<HttpResponse> {
        let deadline = Deadline::new(timeout)?;
        let init = RequestInit::new();
        init.set_method("GET");
        init.set_mode(RequestMode::Cors);
        init.set_credentials(RequestCredentials::Omit);
        init.set_redirect(RequestRedirect::Error);
        init.set_signal(Some(&deadline.controller.signal()));
        let request = Request::new_with_str_and_init(url, &init).map_err(|_| deadline.error())?;
        let promise = fetch(&request).map_err(|_| deadline.error())?;
        let response: Response = JsFuture::from(promise)
            .await
            .map_err(|_| deadline.error())?
            .dyn_into()
            .map_err(|_| deadline.error())?;
        let status = response.status();
        if !(200..300).contains(&status) {
            return Ok(HttpResponse {
                status,
                body: String::new(),
            });
        }
        let text = response.text().map_err(|_| deadline.error())?;
        let body = JsFuture::from(text)
            .await
            .map_err(|_| deadline.error())?
            .as_string()
            .ok_or_else(|| deadline.error())?;
        if deadline.expired.get() {
            return Err(NijikaError::Timeout);
        }
        Ok(HttpResponse { status, body })
    }

    async fn sleep(&self, duration: Duration) {
        let (sender, receiver) = oneshot::channel();
        let mut sender = Some(sender);
        let timer = Timer::new(
            duration.as_millis().min(i32::MAX as u128) as i32,
            move || {
                if let Some(sender) = sender.take() {
                    let _ = sender.send(());
                }
            },
        );
        if let Ok(_timer) = timer {
            let _ = receiver.await;
        }
    }
}
