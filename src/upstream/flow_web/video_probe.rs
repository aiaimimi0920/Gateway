//! Text-to-video contract experiments only. No submit transport, token inputs,
//! credential export or route registration. A quote is not authorization.
use super::{failure, snapshot, wire};
use crate::error::GatewayError;
use serde_json::{json, Value};
use uuid::Uuid;

#[cfg(test)]
mod tests;

pub(super) const RPC: &str = "YhhmEf";
const EXAMPLES: [(&str, u8); 5] = [
    ("abra_t2v_4s", 4),
    ("abra_t2v_8s", 8),
    ("veo_3_1_t2v_lite", 8),
    ("macaron_cookie_t2v_3s", 3),
    ("macaron_cookie_t2v_5s", 5),
];

#[derive(Clone, Copy)]
struct SingleClip<'a> {
    model: &'a str,
    seconds: u8,
    portrait: bool,
    low_resolution: bool,
}

impl SingleClip<'_> {
    fn quote(&self, catalog: &Value) -> Option<u64> {
        let mut variants = catalog["families"]
            .as_array()?
            .iter()
            .filter(|f| f["kind"] == "video" && f["enabled"] == true)
            .filter_map(|f| f["variants"].as_array())
            .flatten()
            .filter(|v| v["id"] == self.model);
        let variant = variants.next()?;
        let spec = &variant["videoSpec"];
        let orientation = if self.portrait {
            "portrait"
        } else {
            "landscape"
        };
        let resolution = if self.low_resolution { "360p" } else { "720p" };
        if variants.next().is_some()
            || spec["mode"] != "text"
            || spec["durationSeconds"] != self.seconds
            || spec["resolution"] != resolution
            || self.low_resolution != self.model.ends_with("_360p")
            || !spec["orientations"]
                .as_array()?
                .iter()
                .any(|o| o == orientation)
        {
            return None;
        }
        variant["credits"].as_u64()
    }

    // Keep the business body separate from HTTP. Never synthesize verification.
    fn draft(&self, project: Uuid, prompt: &str, ids: [Uuid; 3]) -> Value {
        let [first, second, batch] = ids.map(|id| id.to_string().to_ascii_uppercase());
        let aspect = if self.portrait { 1 } else { 2 };
        let mut item = vec![
            json!([null, null, [[[prompt]]]]),
            json!(self.model),
            json!(aspect),
            Value::Null,
            json!([null, null, null, null, first, second]),
        ];
        if self.low_resolution {
            item.extend([Value::Null, Value::Null, json!([4])]);
        }
        json!([
            [item],
            [null, 22, null, null, null, project.to_string()],
            [batch, 2]
        ])
    }
}

pub(super) fn report(catalog: &Value, project: Uuid) -> Value {
    let rows = EXAMPLES.map(|(model, seconds)| {
        let clip = SingleClip {
            model,
            seconds,
            portrait: true,
            low_resolution: false,
        };
        let quote = clip.quote(catalog);
        let item_count = quote.map(|_| {
            let draft = clip.draft(
                project,
                "A paper kite over a quiet lake.",
                std::array::from_fn(|_| Uuid::new_v4()),
            );
            draft[0].as_array().unwrap().len()
        });
        json!({"model":model, "seconds":seconds, "quotedCredits":quote, "draftItems":item_count})
    });
    json!({"available":catalog["available"],"aspect":"9:16","resolution":"720p","cases":rows,
        "generationSubmitted":false,"generationAccepted":false})
}

pub(super) const SINGLE_MODEL: &str = "macaron_cookie_t2v_3s";

pub(super) fn single(catalog: &Value, project: Uuid) -> Option<(u64, Value)> {
    let clip = SingleClip {
        model: SINGLE_MODEL,
        seconds: 3,
        portrait: true,
        low_resolution: false,
    };
    let price = clip.quote(catalog)?;
    let available = catalog["available"].as_str()?.parse::<u64>().ok()?;
    if price > 9 || price > available || project.is_nil() {
        return None;
    }
    let draft = clip.draft(
        project,
        "A red paper kite drifting over a quiet lake at sunset, gentle wind, static camera.",
        std::array::from_fn(|_| Uuid::new_v4()),
    );
    Some((price, draft))
}

// Only report the unique matching row's numeric codes, not the status text,
// request/response data, other RPCs or media URLs. wire owns classification.
pub(super) fn rpc_summary(text: &str) -> Option<Value> {
    let mut result = None;
    for line in text.lines().map(str::trim).filter(|s| s.starts_with('[')) {
        let rows: Vec<Value> = serde_json::from_str(line).ok()?;
        for row in rows {
            if row[1] != RPC || !(row[0] == "wrb.fr" || row[0] == "er") {
                continue;
            }
            if result.is_some() {
                return None;
            }
            let status = &row[5];
            let code = status[0]
                .as_u64()
                .or_else(|| status.as_u64())
                .filter(|n| *n <= 16);
            result = Some(
                json!({"rpcStatus":code,"publicCode":wire::public_error(status),
                "hasPayload":row[2].is_string()}),
            );
        }
    }
    result
}

// Unlike a before/after set difference, a returned media ID cannot be confused
// with an unrelated video created in the same project by another client.
#[derive(Debug)]
pub(super) struct Receipt {
    project: Uuid,
    media: Uuid,
    operation: Uuid,
}

impl Receipt {
    pub(super) fn read_operation(&self) -> super::FlowRead {
        super::FlowRead::Video {
            project_id: self.project,
            media_id: self.media,
        }
    }

    pub(super) fn decode(project: Uuid, text: &str) -> Result<Self, GatewayError> {
        let data = wire::decode_rpc(RPC, text, 4096)?;
        let invalid = || failure("flow_web_video_unconfirmed", "未能确认唯一的视频提交记录。");
        let [row] = data[3].as_array().ok_or_else(invalid)?.as_slice() else {
            return Err(invalid());
        };
        let id = |v: &Value| v.as_str().and_then(snapshot::uuid).ok_or_else(invalid);
        let operation = id(&row[0])?;
        let media = id(&row[2])?;
        if id(&row[1])? != project || operation == media || operation == project || media == project
        {
            return Err(invalid());
        }
        Ok(Self {
            project,
            media,
            operation,
        })
    }

    pub(super) fn status<'a>(&self, snapshot: &'a Value) -> Option<&'a str> {
        if snapshot["kind"] != "videos"
            || snapshot["projectId"].as_str().and_then(snapshot::uuid)? != self.project
        {
            return None;
        }
        let mut matches = snapshot["videos"]
            .as_array()?
            .iter()
            .filter(|v| v["mediaId"].as_str().and_then(snapshot::uuid) == Some(self.media));
        let video = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        video["status"]
            .as_str()
            .filter(|s| matches!(*s, "running" | "failed" | "completed"))
    }
}
