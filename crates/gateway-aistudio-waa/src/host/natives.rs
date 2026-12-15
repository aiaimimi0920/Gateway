//! Host native bindings exposed to the SpiderMonkey DOM and BotGuard realms.

use std::rc::Rc;
use std::time::Duration;

use crate::mozjs::{Call, Handle, JsError, NativeFn, Value};
use crate::web_helpers::{
    decode_text, digest_bytes, encoding_name, parse_url, random_uuid, update_url,
};

use super::{Agent, OwnedHandle, TaskArg, THREAD_AGENT};

impl Agent {
    pub(super) fn define_native(
        &self,
        global: Handle,
        target: Handle,
        name: &str,
        arity: u32,
        func: impl Fn(&Call<'_>) -> Result<(), JsError> + 'static,
    ) -> Result<(), JsError> {
        let handle = OwnedHandle::new(
            &self.cx,
            self.cx
                .new_function(global, name, arity, Rc::new(func) as NativeFn)?,
        );
        self.cx.set(target, name, &Value::Object(handle.get()))
    }

    pub(super) fn install_rust_natives(
        self: &Rc<Self>,
        global: Handle,
        target: Handle,
        realm_name: &str,
        realm_index: usize,
    ) -> Result<(), JsError> {
        let loop_ref = self.event_loop.clone();
        self.define_native(global, target, "schedule", 2, move |call| {
            let (delay, id) = (call.arg_number(0), call.arg_number(1));
            // HTML timers clamp positive delays cleanly; NaN and negative delays fire immediately.
            let wait = if !delay.is_finite() || delay <= 0.0 {
                Duration::ZERO
            } else {
                Duration::from_nanos((delay.min(2_147_483_647.0) * 1_000_000.0) as u64)
            };
            loop_ref.schedule(
                wait,
                Box::new(move || dispatch_on_thread(realm_index, id, TaskArg::Undefined)),
            );
            Ok(())
        })?;
        self.define_native(global, target, "digest", 2, |call| {
            let name = call.arg_string(0);
            let bytes = call.arg_bytes(1).unwrap_or_default();
            call.ret_bytes(&digest_bytes(&name, &bytes))
        })?;
        self.define_native(global, target, "encodingName", 1, |call| {
            call.ret(&Value::String(encoding_name(&call.arg_string(0))))
        })?;
        self.define_native(global, target, "decodeText", 3, |call| {
            let name = call.arg_string(0);
            let data = call.arg_bytes(1).unwrap_or_default();
            let fatal_arg = call.arg(2);
            let fatal = fatal_arg.boolean();
            call.release_value(&fatal_arg);
            match decode_text(&name, &data, fatal) {
                Ok(text) => call.ret(&Value::String(text)),
                Err(()) => Err(JsError::throw(
                    "TypeError",
                    "TextDecoder.decode: Decoding failed.",
                )),
            }
        })?;
        self.define_native(global, target, "parseURL", 2, |call| {
            let input = call.arg_string(0);
            let base_val = call.arg(1);
            let record = match &base_val {
                Value::String(base) => parse_url(&input, Some(base.as_str())),
                _ => parse_url(&input, None),
            };
            call.release_value(&base_val);
            call.ret(&url_json(record))
        })?;
        self.define_native(global, target, "updateURL", 3, |call| {
            let record = update_url(
                &call.arg_string(0),
                &call.arg_string(1),
                &call.arg_string(2),
            );
            call.ret(&url_json(record))
        })?;
        self.define_native(global, target, "randomUUID", 0, |call| {
            call.ret(&Value::String(random_uuid()))
        })?;
        self.define_native(global, target, "randomBytes", 1, |call| {
            let requested = call.arg_number(0);
            let size = if !requested.is_finite() || requested <= 0.0 {
                0
            } else {
                (requested as usize).min(16 << 20)
            };
            let mut data = vec![0u8; size];
            getrandom::getrandom(&mut data).map_err(|_| JsError::msg("随机字节生成失败"))?;
            call.ret_bytes(&data)
        })?;
        if let Some(loader) = &self.image_loader {
            let loader = loader.clone();
            let pending = self.pending.clone();
            let loop_img = self.event_loop.clone();
            self.define_native(global, target, "loadImage", 2, move |call| {
                let (address, id) = (call.arg_string(0), call.arg_number(1));
                loader.submit(address, &pending, &loop_img, move |loaded| {
                    dispatch_on_thread(realm_index, id, TaskArg::Bool(loaded))
                })
            })?;
        }
        if realm_name == "top" {
            let agent = Rc::downgrade(self);
            self.define_native(global, target, "createIframeWindow", 0, move |call| {
                let agent = agent
                    .upgrade()
                    .ok_or_else(|| JsError::msg("WAA 宿主已释放"))?;
                let top_global = agent.top().map(|r| r.global).unwrap_or(0);
                let frame = agent.install_realm("frame", top_global)?;
                call.ret(&Value::Object(frame.global))
            })?;
        }
        Ok(())
    }
}

fn dispatch_on_thread(realm_index: usize, id: f64, arg: TaskArg) {
    let pair = THREAD_AGENT.with(|slot| {
        let agent = slot.borrow().clone()?;
        let realm = agent.realm(realm_index)?;
        Some((agent, realm))
    });
    if let Some((agent, realm)) = pair {
        agent.dispatch(&realm, id, arg.into_value());
    }
}

fn url_json(record: Option<serde_json::Value>) -> Value {
    match record {
        Some(value) => Value::String(value.to_string()),
        None => Value::Null,
    }
}
