//! Read-only Flow catalog. An upstream listing is neither a route nor generation authorization.
use super::{failure, snapshot, video_spec::VideoSpec, FlowSnapshot};
use crate::error::GatewayError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq, Hash)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Image,
    Video,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Family {
    kind: Kind,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    variants: Vec<Variant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Variant {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    credits: Option<u32>,
    #[serde(rename = "videoSpec", skip_serializing_if = "Option::is_none")]
    video_spec: Option<VideoSpec>,
}

fn invalid() -> GatewayError {
    failure(
        "flow_web_catalog_invalid",
        "Flow 模型目录格式异常，未推断生成能力或价格。",
    )
}

// Only an unambiguous single price for this account's tier is meaningful.
// In particular, [null, []] and an absent price do not mean "free".
fn price(usage: &Value, tier: Option<u64>) -> Option<u32> {
    let tier = tier?;
    let mut matched = usage
        .get(4)?
        .as_array()?
        .iter()
        .filter(|s| s.get(0).and_then(Value::as_u64) == Some(tier));
    let [_, body] = matched.next()?.as_array()?.as_slice() else {
        return None;
    };
    if matched.next().is_some() {
        return None;
    }
    let [single] = body.as_array()?.as_slice() else {
        return None;
    };
    let [Value::Null, cost] = single.as_array()?.as_slice() else {
        return None;
    };
    u32::try_from(cost.as_u64()?).ok()
}

pub(super) fn parse(data: &Value, account: &Value) -> Result<FlowSnapshot, GatewayError> {
    let available = snapshot::credits(account)?.to_string();
    let tier = account.get(1).and_then(Value::as_u64);
    let root = data.get(0).and_then(Value::as_array).ok_or_else(invalid)?;
    let mut families = Vec::new();
    let mut seen = HashSet::new();
    for (index, kind) in [(5, Kind::Image), (4, Kind::Video)] {
        let rows = match root.get(index) {
            None | Some(Value::Null) => continue,
            Some(value) => value.as_array().ok_or_else(invalid)?,
        };
        if families.len() + rows.len() > 64 {
            return Err(invalid());
        }
        for row in rows {
            let title = row
                .get(0)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 128
                        && !s.contains("://")
                        && !s.chars().any(char::is_control)
                })
                .ok_or_else(invalid)?;
            let entries = row.get(1).and_then(Value::as_array).ok_or_else(invalid)?;
            if entries.is_empty() || seen.len() + entries.len() > 512 {
                return Err(invalid());
            }
            let mut variants = Vec::with_capacity(entries.len());
            for entry in entries {
                let id = entry
                    .get(0)
                    .and_then(Value::as_str)
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() <= 128
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"_.:=-".contains(&b))
                    })
                    .ok_or_else(invalid)?;
                if !seen.insert((kind, id)) {
                    return Err(invalid());
                }
                variants.push(Variant {
                    id: id.into(),
                    credits: price(entry, tier),
                    video_spec: match kind {
                        Kind::Video => VideoSpec::parse(entry, id),
                        Kind::Image => None,
                    },
                });
            }
            families.push(Family {
                title: title.into(),
                kind,
                enabled: row.get(2).and_then(Value::as_bool),
                variants,
            });
        }
    }
    if families.is_empty() {
        return Err(invalid());
    }
    Ok(FlowSnapshot::Models {
        available,
        families,
    })
}
