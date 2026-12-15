//! A closed set of read-only operations. RPC names and bodies are never client inputs.
use super::{catalog, failure, videos, wire};
use crate::error::GatewayError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

pub(super) fn uuid(id: &str) -> Option<Uuid> {
    Uuid::try_parse(id)
        .ok()
        .filter(|v| id.len() == 36 && !v.is_nil())
}

fn flow_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Uuid, D::Error> {
    uuid(&String::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("invalid Flow UUID"))
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum FlowRead {
    Credits,
    Projects,
    Models,
    Videos(#[serde(deserialize_with = "flow_id")] Uuid),
    Video {
        #[serde(rename = "projectId", deserialize_with = "flow_id")]
        project_id: Uuid,
        #[serde(rename = "mediaId", deserialize_with = "flow_id")]
        media_id: Uuid,
    },
}

impl FlowRead {
    // Both views require a fresh membership check in the same session.
    // The media ID is a local filter, never an upstream selector.
    pub(super) fn project(self) -> Option<Uuid> {
        match self {
            Self::Videos(id) | Self::Video { project_id: id, .. } => Some(id),
            Self::Credits | Self::Projects | Self::Models => None,
        }
    }

    pub(super) fn rpc(self) -> &'static str {
        match self {
            Self::Credits => "nzlxg",
            Self::Projects => "UpteDb",
            Self::Models => "HTrJv",
            Self::Videos(_) | Self::Video { .. } => videos::RPC,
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
    Videos {
        #[serde(rename = "projectId")]
        project_id: String,
        videos: Vec<videos::Video>,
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

pub(super) fn timestamp(value: &Value) -> Option<String> {
    let stamp = value.as_array()?;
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
    if op == FlowRead::Models {
        // Never mix the account tier with a catalog from a different session.
        let (models, credits) = wire::models_and_credits(text)?;
        return catalog::parse(&models, &credits);
    }
    let data = wire::response(op, text)?;
    match op {
        FlowRead::Credits => balance(&data),
        FlowRead::Projects => projects(&data),
        FlowRead::Videos(id) => videos::parse(&data, id, None),
        FlowRead::Video {
            project_id,
            media_id,
        } => videos::parse(&data, project_id, Some(media_id)),
        FlowRead::Models => unreachable!(),
    }
}

pub(super) fn balance(data: &Value) -> Result<FlowSnapshot, GatewayError> {
    Ok(FlowSnapshot::Credits {
        available: credits(data)?.to_string(),
        reset_at: data.get(6).and_then(timestamp),
    })
}

fn collect_project_ids(data: &Value) -> Result<(HashSet<Uuid>, Vec<FlowProject>), GatewayError> {
    // Only the project list has this position. Never walk arbitrary nested IDs
    // or surface asset URLs, raw metadata or an entire batchexecute frame.
    let rows = data.get(0).and_then(Value::as_array).ok_or_else(invalid)?;
    let mut seen = HashSet::new();
    let mut projects = Vec::new();
    for row in rows {
        let id = row.get(0).and_then(Value::as_str).ok_or_else(invalid)?;
        let uuid = uuid(id).ok_or_else(invalid)?;
        if !seen.insert(uuid) || projects.len() == 50 {
            continue;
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
    Ok((seen, projects))
}

pub(super) fn projects(data: &Value) -> Result<FlowSnapshot, GatewayError> {
    let (seen, projects) = collect_project_ids(data)?;
    Ok(FlowSnapshot::Projects {
        truncated: seen.len() > projects.len(),
        projects,
    })
}

pub(super) fn require_project(text: &str, id: Uuid) -> Result<(), GatewayError> {
    let payload = wire::response(FlowRead::Projects, text)?;
    let (seen, _) = collect_project_ids(&payload)?;
    if seen.contains(&id) {
        return Ok(());
    }
    Err(failure(
        "flow_web_project_not_listed",
        "所选项目不在当前账号的可查列表内，请重新读取项目。",
    ))
}
