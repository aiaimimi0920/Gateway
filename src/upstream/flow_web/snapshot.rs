//! A closed set of read-only operations. RPC names and bodies are never client inputs.
use super::{catalog, failure, wire};
use crate::error::GatewayError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FlowRead {
    Credits,
    Projects,
    Models,
}

impl FlowRead {
    pub(super) fn rpc(self) -> &'static str {
        match self {
            Self::Credits => "nzlxg",
            Self::Projects => "UpteDb",
            Self::Models => "HTrJv",
        }
    }

    pub(super) fn rpc_ids(self) -> &'static str {
        match self {
            Self::Models => "HTrJv,nzlxg",
            _ => self.rpc(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FlowSnapshot {
    Credits {
        // Decimal, not a JS number: preserve the entire upstream integer range.
        available: String,
        #[serde(rename = "resetAt", skip_serializing_if = "Option::is_none")]
        reset_at: Option<String>,
    },
    Projects {
        projects: Vec<FlowProject>,
        truncated: bool,
    },
    Models {
        available: String,
        families: Vec<catalog::Family>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowProject {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}

fn invalid() -> GatewayError {
    failure(
        "flow_web_rpc_invalid",
        "Google Flow 未返回可识别的只读数据。",
    )
}

pub(super) fn credits(data: &Value) -> Result<u64, GatewayError> {
    let fields = data.as_array().ok_or_else(invalid)?;
    match fields.first() {
        Some(Value::Null) => fields.get(5).and_then(Value::as_u64),
        value => value.and_then(Value::as_u64),
    }
    .ok_or_else(invalid)
}

fn reset_time(data: &Value) -> Option<String> {
    let stamp = data.get(6)?.as_array()?;
    let seconds = stamp.first()?.as_i64()?;
    if seconds <= 0 || stamp.len() > 2 {
        return None;
    }
    let mut time = OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    if let Some(nanos) = stamp.get(1) {
        time = time
            .replace_nanosecond(u32::try_from(nanos.as_u64()?).ok()?)
            .ok()?;
    }
    time.format(&Rfc3339).ok()
}

pub(super) fn decode(op: FlowRead, text: &str) -> Result<FlowSnapshot, GatewayError> {
    let data = wire::response(op, text)?;
    match op {
        FlowRead::Credits => balance(&data),
        FlowRead::Projects => projects(&data),
        // Never mix the account tier with a catalog from a different session.
        FlowRead::Models => catalog::parse(&data, &wire::response(FlowRead::Credits, text)?),
    }
}

pub(super) fn balance(data: &Value) -> Result<FlowSnapshot, GatewayError> {
    Ok(FlowSnapshot::Credits {
        available: credits(data)?.to_string(),
        reset_at: reset_time(data),
    })
}

pub(super) fn projects(data: &Value) -> Result<FlowSnapshot, GatewayError> {
    // Only the project list has this position. Never walk arbitrary nested IDs
    // or surface asset URLs, raw metadata or an entire batchexecute frame.
    let rows = data.get(0).and_then(Value::as_array).ok_or_else(invalid)?;
    let mut seen = HashSet::new();
    let mut projects = Vec::new();
    for row in rows {
        let id = row.get(0).and_then(Value::as_str).ok_or_else(invalid)?;
        let uuid = uuid::Uuid::try_parse(id).map_err(|_| invalid())?;
        if id.len() != 36 || uuid.is_nil() {
            return Err(invalid());
        }
        if !seen.insert(uuid) {
            continue;
        }
        if projects.len() == 50 {
            break;
        }
        let title = row
            .get(1)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 256
                    && !s.chars().any(char::is_control)
                    && !s.contains("://")
                    && uuid::Uuid::try_parse(s).is_err()
            });
        projects.push(FlowProject {
            id: uuid.to_string(),
            title: title.map(str::to_owned),
        });
    }
    Ok(FlowSnapshot::Projects {
        truncated: seen.len() > projects.len(),
        projects,
    })
}
