//! Typed Component Model runtime and generated WIT exports for YRChat plugins.
//!
//! `export_plugin!` keeps the guest runtime in a `OnceLock<Mutex<Runtime<_>>>` instead of a
//! `static mut`, so plugin state is only ever reached through safe code. A mutex is enough on
//! `wasm32-wasip2`: the guest component is single-threaded, so no second thread can contend for
//! the lock, and the guard is never held across a host call.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

wit_bindgen::generate!({
    world: "yrchat-plugin",
    path: "../../wit",
    pub_export_macro: true,
    default_bindings_module: "$crate",
});

pub use exports::yrchat::plugin::guest::{Guest, HostResult, Invocation, Response};
pub use yrchat::plugin::protocol::{
    AiChatRequest, AiVisionRequest, CharacterEmotionRequest, CharacterProfileRequest, Effect,
    HostRequest, NetworkRequest,
};

pub enum PluginResponse<C> {
    Complete(Value),
    Effect {
        request: HostRequest,
        continuation: C,
    },
    Error(String),
}

impl<C> PluginResponse<C> {
    pub fn complete(value: impl Into<Value>) -> Self {
        Self::Complete(value.into())
    }

    pub fn effect(request: HostRequest, continuation: C) -> Self {
        Self::Effect {
            request,
            continuation,
        }
    }

    pub fn ai_chat(request: AiChatRequest, continuation: C) -> Self {
        Self::effect(HostRequest::AiChat(request), continuation)
    }

    pub fn ai_vision(request: AiVisionRequest, continuation: C) -> Self {
        Self::effect(HostRequest::AiVision(request), continuation)
    }

    pub fn character_profile(request: CharacterProfileRequest, continuation: C) -> Self {
        Self::effect(HostRequest::CharacterProfile(request), continuation)
    }

    pub fn character_emotion(request: CharacterEmotionRequest, continuation: C) -> Self {
        Self::effect(HostRequest::CharacterEmotion(request), continuation)
    }

    pub fn network(request: NetworkRequest, continuation: C) -> Self {
        Self::effect(HostRequest::Network(request), continuation)
    }

    pub fn private_storage_get(key: impl Into<String>, continuation: C) -> Self {
        Self::effect(HostRequest::PrivateStorageGet(key.into()), continuation)
    }

    pub fn private_storage_set(
        key: impl Into<String>,
        value: impl Into<Vec<u8>>,
        continuation: C,
    ) -> Self {
        Self::effect(
            HostRequest::PrivateStorageSet((key.into(), value.into())),
            continuation,
        )
    }

    pub fn provider(name: impl Into<String>, payload: impl Into<Vec<u8>>, continuation: C) -> Self {
        Self::effect(
            HostRequest::Provider((name.into(), payload.into())),
            continuation,
        )
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::Error(message.into())
    }
}

pub trait Plugin: Default {
    type Continuation;

    fn handle(&mut self, operation: &str, payload: Value) -> PluginResponse<Self::Continuation>;

    fn resume(
        &mut self,
        continuation: Self::Continuation,
        result: PluginHostResult,
    ) -> PluginResponse<Self::Continuation>;
}

#[derive(Debug, Clone)]
pub struct PluginHostResult {
    pub ok: bool,
    pub value: Value,
    pub error: String,
}

impl PluginHostResult {
    pub fn ok(value: impl Into<Value>) -> Self {
        Self {
            ok: true,
            value: value.into(),
            error: String::new(),
        }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            value: Value::Null,
            error: message.into(),
        }
    }
}

pub struct Runtime<P: Plugin> {
    plugin: P,
    pending: BTreeMap<u64, P::Continuation>,
    next_effect_id: u64,
}

impl<P: Plugin> Default for Runtime<P> {
    fn default() -> Self {
        Self {
            plugin: P::default(),
            pending: BTreeMap::new(),
            next_effect_id: 1,
        }
    }
}

impl<P: Plugin> Runtime<P> {
    pub fn invoke(&mut self, request: Invocation) -> Response {
        let payload = match from_cbor(&request.payload) {
            Ok(payload) => payload,
            Err(error) => return Response::Error(error),
        };
        let response = self.plugin.handle(&request.operation, payload);
        self.materialize(response)
    }

    pub fn resume(&mut self, effect_id: u64, result: HostResult) -> Response {
        let Some(continuation) = self.pending.remove(&effect_id) else {
            return Response::Error(format!("Unknown or completed effect ID: {effect_id}"));
        };
        let result = match result {
            HostResult::Ok(bytes) => match from_cbor(&bytes) {
                Ok(value) => PluginHostResult {
                    ok: true,
                    value,
                    error: String::new(),
                },
                Err(error) => return Response::Error(error),
            },
            HostResult::Error(error) => PluginHostResult {
                ok: false,
                value: Value::Null,
                error,
            },
        };
        let response = self.plugin.resume(continuation, result);
        self.materialize(response)
    }

    fn materialize(&mut self, response: PluginResponse<P::Continuation>) -> Response {
        match response {
            PluginResponse::Complete(value) => match to_cbor(&value) {
                Ok(bytes) => Response::Complete(bytes),
                Err(error) => Response::Error(error),
            },
            PluginResponse::Error(message) => Response::Error(message),
            PluginResponse::Effect {
                request,
                continuation,
            } => {
                let id = self.next_effect_id;
                self.next_effect_id = self.next_effect_id.wrapping_add(1).max(1);
                self.pending.insert(id, continuation);
                Response::Effect(Effect { id, request })
            }
        }
    }
}

pub fn from_cbor<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    ciborium::from_reader(bytes).map_err(|error| format!("Invalid CBOR payload: {error}"))
}

pub fn to_cbor<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    ciborium::into_writer(value, &mut bytes)
        .map_err(|error| format!("Failed to encode CBOR payload: {error}"))?;
    Ok(bytes)
}

#[macro_export]
macro_rules! export_plugin {
    ($plugin:ty) => {
        struct YrchatGuest;

        fn yrchat_plugin_runtime() -> ::std::sync::MutexGuard<'static, $crate::Runtime<$plugin>> {
            static RUNTIME: ::std::sync::OnceLock<::std::sync::Mutex<$crate::Runtime<$plugin>>> =
                ::std::sync::OnceLock::new();
            RUNTIME
                .get_or_init(|| ::std::sync::Mutex::new($crate::Runtime::default()))
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        impl $crate::Guest for YrchatGuest {
            fn invoke(request: $crate::Invocation) -> $crate::Response {
                yrchat_plugin_runtime().invoke(request)
            }

            fn resume(effect_id: u64, result: $crate::HostResult) -> $crate::Response {
                yrchat_plugin_runtime().resume(effect_id, result)
            }
        }

        $crate::export!(YrchatGuest);
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Counter;

    impl Plugin for Counter {
        type Continuation = u64;

        fn handle(&mut self, operation: &str, payload: Value) -> PluginResponse<u64> {
            match operation {
                "complete" => PluginResponse::complete(json!({ "payload": payload })),
                "effect" => PluginResponse::ai_chat(
                    AiChatRequest {
                        system: "system".to_string(),
                        user: "user".to_string(),
                        use_character: false,
                    },
                    7,
                ),
                other => PluginResponse::error(format!("Unknown operation: {other}")),
            }
        }

        fn resume(&mut self, continuation: u64, result: PluginHostResult) -> PluginResponse<u64> {
            PluginResponse::complete(json!({
                "continuation": continuation,
                "ok": result.ok,
                "value": result.value,
            }))
        }
    }

    fn invocation(operation: &str, payload: &Value) -> Invocation {
        Invocation {
            operation: operation.to_string(),
            payload: to_cbor(payload).expect("payload encodes as CBOR"),
        }
    }

    fn effect_id(response: Response) -> u64 {
        match response {
            Response::Effect(effect) => effect.id,
            Response::Complete(_) | Response::Error(_) => panic!("expected an effect response"),
        }
    }

    #[test]
    fn completes_invocations_and_resumed_effects() {
        let mut runtime = Runtime::<Counter>::default();
        let response = runtime.invoke(invocation("complete", &json!({ "round": 1 })));
        let Response::Complete(bytes) = response else {
            panic!("expected a complete response");
        };
        let value: Value = from_cbor(&bytes).expect("response decodes as CBOR");
        assert_eq!(value, json!({ "payload": { "round": 1 } }));

        let response = runtime.invoke(invocation("effect", &json!({})));
        let id = effect_id(response);
        let response = runtime.resume(
            id,
            HostResult::Ok(to_cbor(&json!({ "answer": 42 })).unwrap()),
        );
        let Response::Complete(bytes) = response else {
            panic!("expected a complete response");
        };
        let value: Value = from_cbor(&bytes).expect("response decodes as CBOR");
        assert_eq!(
            value,
            json!({ "continuation": 7, "ok": true, "value": { "answer": 42 } })
        );
    }

    #[test]
    fn rejects_invalid_cbor_payloads() {
        let mut runtime = Runtime::<Counter>::default();
        let response = runtime.invoke(Invocation {
            operation: "complete".to_string(),
            payload: vec![0xff],
        });
        assert!(matches!(response, Response::Error(_)));
    }

    #[test]
    fn rejects_unknown_effect_ids() {
        let mut runtime = Runtime::<Counter>::default();
        let response = runtime.resume(42, HostResult::Error("boom".to_string()));
        assert!(matches!(response, Response::Error(_)));
    }

    #[test]
    fn round_trips_cbor_values() {
        let value = json!({ "name": "yrchat", "rounds": [1, 2, 3], "done": false });
        let bytes = to_cbor(&value).expect("value encodes as CBOR");
        let decoded: Value = from_cbor(&bytes).expect("value decodes as CBOR");
        assert_eq!(decoded, value);
    }

    #[test]
    fn assigns_unique_increasing_effect_ids() {
        let mut runtime = Runtime::<Counter>::default();
        let first = effect_id(runtime.invoke(invocation("effect", &json!({}))));
        let second = effect_id(runtime.invoke(invocation("effect", &json!({}))));
        assert_ne!(first, second);
        assert_eq!(second, first + 1);
    }
}
