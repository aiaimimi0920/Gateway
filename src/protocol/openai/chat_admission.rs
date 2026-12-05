//! Root adapter: only the Gateway owns canonical response dispatch.
use crate::protocol::{canonical::CanonicalRelayResponse, openai};
use serde_json::Value;

pub(crate) use gateway_provider_kit::openai_chat_admission::{validate, validate_usage};

pub(crate) fn unpack(body: &Value) -> Result<CanonicalRelayResponse, ()> {
    validate(body)?;
    openai::unpack_openai_response(body).map_err(|_| ())
}
