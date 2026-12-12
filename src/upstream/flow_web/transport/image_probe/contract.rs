//! Synchronous, no-reference, one-image probe. No challenge implementation
//! or second submission path. See the Flow contract for the public fixtures.
use super::{failure, wire, GatewayError, IMAGE, MODEL};
use serde_json::{json, Value};
use uuid::Uuid;

pub(super) struct SingleImage<'a> {
    pub project: &'a str,
    pub prompt: &'a str,
    pub seed: u32,
    pub batch: Uuid,
}

impl SingleImage<'_> {
    pub fn form(&self, at: &str) -> String {
        // Count is the number of entries, not the aspect enum at entry[4].
        const PORTRAIT_9_16: u8 = 2;
        let context = json!([null, 22, null, null, null, self.project]);
        let item = json!([
            null,
            null,
            null,
            self.seed,
            PORTRAIT_9_16,
            MODEL,
            null,
            context,
            [[[self.prompt]]],
            null,
            null,
            null
        ]);
        let batch = self.batch.to_string().to_ascii_uppercase();
        let payload = json!([null, [item], 1, context, [batch]]);
        wire::encode_form(
            &[json!([IMAGE, payload.to_string(), null, "generic"])],
            Some(at),
        )
    }

    // A matching record, not a downloaded asset or proof of which model rendered it.
    pub fn decode(&self, text: &str) -> Result<[u32; 2], GatewayError> {
        let payload = wire::decode_rpc(IMAGE, text, 4096)?;
        self.dimensions(&payload).ok_or_else(|| {
            failure(
                "flow_web_image_unconfirmed",
                "Flow 未返回可与本次单图请求关联的完整图片记录，未自动重发。",
            )
        })
    }

    fn dimensions(&self, payload: &Value) -> Option<[u32; 2]> {
        let row = single(&payload[0])?;
        // Known layouts: [[media], ...] or [[[media]], [[workflow]], ...].
        // Never walk arbitrary nested lists: they can contain reference images.
        let wrapped = row[0].is_array();
        let media = if wrapped { single(row)? } else { row };
        let id = uuid(&media[0])?;
        let project = Uuid::try_parse(self.project).ok()?;
        if !media[1].is_null() && uuid(&media[1])? != project {
            return None;
        }
        if wrapped || !payload[1].is_null() {
            let sibling = single(&payload[1])?;
            let workflow = if wrapped { single(sibling)? } else { sibling };
            let meta = &workflow[3];
            if uuid(&workflow[0])? != uuid(&media[2])?
                || uuid(&workflow[4])? != project
                || uuid(&meta[4])? != id
                || (!meta[5].is_null() && uuid(&meta[5])? != self.batch)
            {
                return None;
            }
        } else if media[1].is_null() {
            return None;
        }
        let status = &media[5][8];
        if (!media[5].is_null() && !media[5].is_array())
            || (!status.is_null() && status[0] != 3)
            || !media[7].is_null()
        {
            return None;
        }
        let image = &media[6];
        let details = &image[0];
        if details[1] != self.seed || details[7] != self.prompt {
            return None;
        }
        let link = if details[13].is_null() && !wrapped {
            &image[1][3]
        } else {
            &details[13]
        };
        let url = url::Url::parse(link.as_str()?).ok()?;
        if url.scheme() != "https"
            || url.host_str() != Some("flow-content.google")
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || Uuid::try_parse(url.path().strip_prefix("/image/")?).ok()? != id
        {
            return None;
        }
        let positive = |v: &Value| u32::try_from(v.as_u64()?).ok().filter(|n| *n > 0);
        Some([positive(&image[2][0])?, positive(&image[2][1])?])
    }
}

fn single(value: &Value) -> Option<&Value> {
    let [entry] = value.as_array()?.as_slice() else {
        return None;
    };
    Some(entry)
}

fn uuid(value: &Value) -> Option<Uuid> {
    let text = value.as_str()?;
    let id = Uuid::try_parse(text).ok()?;
    (text.len() == 36 && !id.is_nil()).then_some(id)
}

const PROJECT: &str = "a1111111-1111-4111-8111-111111111111";
const MEDIA: &str = "b2222222-2222-4222-8222-222222222222";
const WORKFLOW: &str = "c3333333-3333-4333-8333-333333333333";
const BATCH: &str = "D4444444-4444-4444-8444-444444444444";

fn fixture() -> SingleImage<'static> {
    SingleImage {
        project: PROJECT,
        prompt: "一把\"蓝壶\" & café + 50%\n水彩",
        seed: 12345,
        batch: Uuid::try_parse(BATCH).unwrap(),
    }
}

#[test]
fn flow_web_image_form_preserves_single_portrait_business_fields_and_escaping() {
    let request = fixture();
    let encoded = request.form("fixture+=&%");
    let pairs: Vec<_> = url::form_urlencoded::parse(encoded.as_bytes()).collect();
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0].0, "f.req");
    assert_eq!(pairs[1].0, "at");
    assert_eq!(pairs[1].1, "fixture+=&%");
    let frame: Value = serde_json::from_str(&pairs[0].1).unwrap();
    let body = frame[0][0][1].as_str().unwrap();
    assert_eq!(frame, json!([[["ogiZ0b", body, null, "generic"]]]));
    let ctx = json!([null, 22, null, null, null, PROJECT]);
    let item = json!([
        null,
        null,
        null,
        12345,
        2,
        "BELUGA_THINKING_MED",
        null,
        ctx,
        [[["一把\"蓝壶\" & café + 50%\n水彩"]]],
        null,
        null,
        null
    ]);
    assert_eq!(
        serde_json::from_str::<Value>(body).unwrap(),
        json!([null, [item], 1, ctx, [BATCH]])
    );
}

fn wrapped_payload() -> Value {
    let url = format!("https://flow-content.google/image/{MEDIA}?Signature=private");
    let details = json!([
        null,
        12345,
        null,
        null,
        null,
        null,
        1,
        fixture().prompt,
        25,
        null,
        null,
        WORKFLOW,
        null,
        url,
        3
    ]);
    let media = json!([
        MEDIA,
        null,
        WORKFLOW,
        null,
        null,
        null,
        [details, null, [1530, 2720]]
    ]);
    let workflow = json!([
        WORKFLOW,
        null,
        null,
        ["title", null, null, null, MEDIA, BATCH],
        PROJECT
    ]);
    json!([[[media]], [[workflow]]])
}

fn frame(payload: &Value) -> String {
    let rows = json!([[
        "wrb.fr",
        "ogiZ0b",
        payload.to_string(),
        null,
        null,
        null,
        "generic"
    ]]);
    format!(")]}}'\n{rows}\n")
}

#[test]
fn flow_web_image_decodes_a_single_linked_record_without_assuming_a_client_media_id() {
    let request = fixture();
    let payload = wrapped_payload();
    assert_eq!(request.decode(&frame(&payload)).unwrap(), [1530, 2720]);
    let mut media = payload[0][0][0].clone();
    media[1] = json!(PROJECT);
    media[5] = json!([null, null, null, null, null, null, null, null, [3]]);
    media[6][1] = json!([null, null, null, media[6][0][13].take()]);
    assert_eq!(
        request.decode(&frame(&json!([[media]]))).unwrap(),
        [1530, 2720]
    );
}

#[test]
fn flow_web_image_rejects_unrelated_ambiguous_incomplete_and_failed_records() {
    let request = fixture();
    let valid = wrapped_payload();
    for (path, bad) in [
        ("/0", json!([valid[0][0], valid[0][0]])),
        ("/1", json!([])),
        ("/1/0", json!([valid[1][0][0], valid[1][0][0]])),
        ("/1/0/0/0", json!(MEDIA)),
        ("/1/0/0/3/4", json!(WORKFLOW)),
        ("/1/0/0/3/5", json!(WORKFLOW)),
        ("/1/0/0/4", json!(WORKFLOW)),
        ("/0/0/0/1", json!(WORKFLOW)),
        ("/0/0/0/6", json!([])),
        ("/0/0/0/6/0/1", json!(999)),
        ("/0/0/0/6/0/7", json!("unrelated")),
        ("/0/0/0/6/0/13", Value::Null),
        (
            "/0/0/0/6/0/13",
            json!(format!("https://flow-content.google.invalid/image/{MEDIA}")),
        ),
        (
            "/0/0/0/6/0/13",
            json!(format!("https://flow-content.google/image/{WORKFLOW}")),
        ),
        ("/0/0/0/6/2", json!([0, 2720])),
        ("/0/0/0/6/2", json!([1530, "2720"])),
    ] {
        let mut payload = valid.clone();
        *payload.pointer_mut(path).unwrap() = bad;
        let err = request.decode(&frame(&payload)).unwrap_err();
        assert_eq!(
            err.code.as_deref(),
            Some("flow_web_image_unconfirmed"),
            "{path}"
        );
        assert!(!err.retryable && !err.message.contains("private"));
    }
    for state in [json!([1]), json!([4]), json!([-1]), json!(["3"]), json!([])] {
        let mut payload = valid.clone();
        payload[0][0][0][5] = json!([null, null, null, null, null, null, null, null, state]);
        assert!(request.decode(&frame(&payload)).is_err());
    }
    let text = frame(&valid);
    assert!(request.decode(&format!("{text}{text}")).is_err());
    let refusal = json!([[
        "wrb.fr",
        "ogiZ0b",
        null,
        null,
        null,
        [3, null, [["PUBLIC_ERROR_UNUSUAL_ACTIVITY"]]],
        "generic"
    ]]);
    let error = request.decode(&refusal.to_string()).unwrap_err();
    assert_eq!(error.code.as_deref(), Some("flow_web_unusual_activity"));
}
