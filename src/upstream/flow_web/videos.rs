//! Project media listing. Only expose identified video records; prompts,
//! signed URLs, detailed errors and other project data stay out of the console.
use super::{failure, snapshot, FlowSnapshot};
use crate::error::GatewayError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub(super) const RPC: &str = "Zzl0ze";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Running,
    Completed,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    media_id: String,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    created_at: Option<String>,
}

fn invalid() -> GatewayError {
    failure(
        "flow_web_videos_invalid",
        "Flow 项目媒体数据异常，未推断视频任务状态。",
    )
}

fn id(value: &Value) -> Result<Uuid, GatewayError> {
    value.as_str().and_then(snapshot::uuid).ok_or_else(invalid)
}

fn status(detail: &Value) -> Status {
    let field = &detail[8];
    match field[0].as_u64().or_else(|| field.as_u64()) {
        Some(1 | 2 | 6) => Status::Running,
        Some(3) => Status::Completed,
        Some(4 | 5 | 7) => Status::Failed,
        _ => Status::Unknown,
    }
}

// A pending task may not yet have a video file. Only accept an explicit
// video scene linked by both scene ID and media ID in the selected project.
fn video_scenes(data: &Value, project: Uuid) -> Result<HashSet<(Uuid, Uuid)>, GatewayError> {
    let mut scenes = HashSet::new();
    let rows = match &data[1] {
        Value::Null => return Ok(scenes),
        Value::Array(rows) => rows,
        _ => return Err(invalid()),
    };
    for row in rows {
        if !row.is_array() {
            return Err(invalid());
        }
        if row[3][2] == true && !row[3][4].is_null() {
            if id(&row[4])? != project {
                return Err(invalid());
            }
            scenes.insert((id(&row[0])?, id(&row[3][4])?));
        }
    }
    Ok(scenes)
}

fn media_rows(data: &Value) -> Result<&[Value], GatewayError> {
    match data.as_array().ok_or_else(invalid)?.as_slice() {
        [_, _, Value::Array(rows), ..] => Ok(rows),
        // Empty projects omit both repeated fields. Accept this only when
        // the adjacent model listing identifies the project response.
        [Value::Null, Value::Null, Value::Null, Value::Array(models), ..]
            if matches!(
                models.first().and_then(Value::as_array).map(Vec::as_slice),
                Some([Value::String(_), Value::Number(_), Value::String(_), ..])
            ) =>
        {
            Ok(&[])
        }
        _ => Err(invalid()),
    }
}

pub(super) fn parse(
    data: &Value,
    project: Uuid,
    selected: Option<Uuid>,
) -> Result<FlowSnapshot, GatewayError> {
    let rows = media_rows(data)?;
    let scenes = video_scenes(data, project)?;
    let mut seen = HashMap::new();
    let mut videos = Vec::new();
    let mut truncated = false;
    for row in rows {
        let media = id(&row[0])?;
        if id(&row[1])? != project {
            return Err(invalid());
        }
        // Filter before the console's 50-row cap. Keep scanning after a match:
        // a contradictory duplicate must not produce a false terminal status.
        if selected.is_some_and(|target| target != media) {
            continue;
        }
        let video = match &row[7] {
            Value::Array(items) => !items.is_empty(),
            Value::Null => false,
            _ => return Err(invalid()),
        };
        let linked = row[2]
            .as_str()
            .and_then(snapshot::uuid)
            .is_some_and(|scene| scenes.contains(&(scene, media)));
        if !video && !linked {
            continue;
        }
        let detail = &row[5];
        let status = status(detail);
        let created_at = snapshot::timestamp(&detail[0]);
        if let Some(previous) = seen.insert(media, (status, created_at.clone())) {
            if previous != (status, created_at) {
                return Err(invalid());
            }
            continue;
        }
        if videos.len() == 50 {
            truncated = true;
            continue;
        }
        videos.push(Video {
            media_id: media.to_string(),
            status,
            created_at,
        });
    }
    Ok(FlowSnapshot::Videos {
        project_id: project.to_string(),
        videos,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upstream::flow_web::{wire, FlowRead};
    use serde_json::json;

    fn frame(rpc: &str, data: Value) -> String {
        json!([["wrb.fr", rpc, data.to_string()]]).to_string()
    }

    #[test]
    fn flow_web_videos_require_a_listed_project_and_fixed_envelope() {
        let project = Uuid::new_v4();
        let id = project.to_string();
        let op = serde_json::from_value::<FlowRead>(json!({"videos":id})).unwrap();
        assert_eq!(op, FlowRead::Videos(project));
        let form: HashMap<_, _> = url::form_urlencoded::parse(wire::form(op, None).as_bytes())
            .into_owned()
            .collect();
        let args = json!([format!("projects/{id}"), null, null, null, [1]]).to_string();
        assert_eq!(
            serde_json::from_str::<Value>(&form["f.req"]).unwrap(),
            json!([[["Zzl0ze", args, null, "generic"]]])
        );
        let projects = frame("UpteDb", json!([[[id]]]));
        snapshot::require_project(&projects, project).unwrap();
        assert!(snapshot::require_project(&projects, Uuid::new_v4()).is_err());
        assert!(snapshot::require_project(&frame(RPC, json!([[[id]]])), project).is_err());
    }

    #[test]
    fn flow_web_videos_isolate_task_failures_redact_and_require_positive_video_evidence() {
        let project = Uuid::new_v4();
        let p = project.to_string();
        let ids = (0..5)
            .map(|_| Uuid::new_v4().to_string())
            .collect::<Vec<_>>();
        let scene = Uuid::new_v4().to_string();
        let scenes = json!([[scene, null, null, ["private", null, true, null, ids[2]], p]]);
        let mut rows = Vec::new();
        for (i, code) in [
            json!([3]),
            json!([4, "PUBLIC_ERROR_PRIVATE"]),
            json!([2]),
            json!([99]),
            json!(null),
        ]
        .into_iter()
        .enumerate()
        {
            let detail = json!([
                [1793978277, 133765000],
                "private",
                null,
                null,
                null,
                "https://private.invalid",
                null,
                null,
                code
            ]);
            let video = if matches!(i, 2 | 4) {
                Value::Null
            } else {
                json!([["private"]])
            };
            rows.push(json!([ids[i], p, scene, "CAE", null, detail, null, video]));
        }
        rows[4][6] = json!([["image"]]);
        rows.push(rows[0].clone());
        let op = FlowRead::Videos(project);
        let text = frame(RPC, json!([null, scenes, rows]));
        let read = serde_json::to_value(snapshot::decode(op, &text).unwrap()).unwrap();
        assert_eq!(read["projectId"], p);
        assert_eq!(read["videos"].as_array().unwrap().len(), 4);
        for (i, expected) in ["completed", "failed", "running", "unknown"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(read["videos"][i]["mediaId"], ids[i]);
            assert_eq!(read["videos"][i]["status"], expected);
        }
        assert!(read["videos"][0]["createdAt"]
            .as_str()
            .unwrap()
            .ends_with(".133765Z"));
        assert!(!read.to_string().to_lowercase().contains("private"));
        assert!(snapshot::decode(FlowRead::Videos(Uuid::new_v4()), &text).is_err());
        rows[0][5][8] = json!([4]);
        assert!(parse(&json!([null, scenes, rows]), project, None).is_err());
        let denial = json!([["wrb.fr", RPC, "[null,[],[]]", null, null, [7, "private"]]]);
        assert!(snapshot::decode(op, &denial.to_string()).is_err());
    }

    #[test]
    fn flow_web_exact_video_is_scoped_before_truncation_and_never_guesses() {
        let project = Uuid::new_v4();
        let media = Uuid::new_v4();
        let id = media.to_string();
        let p = project.to_string();
        let op = serde_json::from_value::<FlowRead>(json!({"video":{"projectId":p,"mediaId":id}}))
            .unwrap();
        assert_eq!(op.project(), Some(project));
        assert_eq!(op.rpc_ids(), FlowRead::Videos(project).rpc_ids());
        assert_eq!(
            wire::form(op, None),
            wire::form(FlowRead::Videos(project), None)
        );

        let clip = |uuid: Uuid, code: u8| {
            json!([
                uuid.to_string(),
                p,
                null,
                null,
                null,
                [null, "private", null, null, null, null, null, null, [code]],
                null,
                [["private"]]
            ])
        };
        let read = |rows: &[Value]| {
            snapshot::decode(op, &frame(RPC, json!([null, [], rows])))
                .map(|s| serde_json::to_value(s).unwrap())
        };
        let mut rows: Vec<_> = (0..50).map(|_| clip(Uuid::new_v4(), 3)).collect();
        assert_eq!(read(&rows).unwrap()["videos"], json!([]));
        rows.push(clip(media, 2));
        rows.push(clip(media, 2));
        assert_eq!(
            read(&rows).unwrap(),
            json!({
                "kind":"videos", "projectId":p, "truncated":false,
                "videos":[{"mediaId":id,"status":"running"}]
            })
        );
        rows.push(clip(media, 3));
        assert!(read(&rows).is_err());
        let mut foreign = clip(media, 3);
        foreign[1] = json!(Uuid::new_v4().to_string());
        assert!(read(&[foreign]).is_err());
    }

    #[test]
    fn flow_web_video_results_are_bounded_and_missing_is_not_empty() {
        let project = Uuid::new_v4();
        let rows = (0..51)
            .map(|_| {
                json!([
                    Uuid::new_v4().to_string(),
                    project.to_string(),
                    null,
                    null,
                    null,
                    null,
                    null,
                    [[1]]
                ])
            })
            .collect::<Vec<_>>();
        let result =
            serde_json::to_value(parse(&json!([null, [], rows]), project, None).unwrap()).unwrap();
        assert_eq!(result["truncated"], true);
        assert_eq!(result["videos"].as_array().unwrap().len(), 50);
        assert!(parse(&json!([null, [], []]), project, None).is_ok());
        let empty = json!([
            null,
            null,
            null,
            [["model", 3, "Model", [null]]],
            null,
            null,
            null,
            [null, null, null, null, 1]
        ]);
        let read = snapshot::decode(FlowRead::Videos(project), &frame(RPC, empty)).unwrap();
        assert_eq!(
            serde_json::to_value(read).unwrap(),
            json!({
                "kind":"videos","projectId":project.to_string(),"videos":[],"truncated":false
            })
        );
        for bad in [
            json!([]),
            json!([null, null, null, []]),
            json!([null, null, null, [["unrelated"]]]),
            json!([null, [["scene"]], null, [["model", 3, "Model"]]]),
            json!([null, [], null]),
            json!([null, {}, []]),
            json!([null, [false], []]),
            json!([null, [], [null]]),
        ] {
            assert!(parse(&bad, project, None).is_err());
        }
        let op = FlowRead::Videos(project);
        assert!(wire::response(op, &frame(RPC, json!([null, [], vec![0; 65536]]))).is_err());
    }
}
