//! Opt-in only: one quoted image on the selected account's sole existing project.
//! No browser, alternate credential, challenge provider, XSRF retry or second submit.
use super::*;
use crate::upstream::flow_web::{material, snapshot, ProviderAccountPayload};
use rand::Rng;
use serde_json::{json, Value};
use std::{env, path::Path, time::Duration};
use uuid::Uuid;

mod contract;

const IMAGE: &str = "ogiZ0b";
const MODEL: &str = "BELUGA_THINKING_MED";
const PROMPT: &str =
    "A single blue ceramic teapot on a pale yellow table, watercolor illustration, no text.";

fn quote(catalog: &Value, cap: u64) -> Option<u64> {
    let available = catalog["available"].as_str()?.parse::<u64>().ok()?;
    let mut matches = catalog["families"]
        .as_array()?
        .iter()
        .filter(|f| f["kind"] == "image" && f["enabled"] == true)
        .filter_map(|f| f["variants"].as_array())
        .flatten()
        .filter(|v| v["id"] == MODEL);
    let price = matches.next()?["credits"].as_u64()?;
    (matches.next().is_none() && price <= cap && price <= available).then_some(price)
}

async fn inspect(
    client: &rquest::Client,
    cookies: &mut FlowCookies,
    operation: FlowRead,
) -> Result<Value, GatewayError> {
    let text = read(client, cookies, operation).await?;
    let snapshot = snapshot::decode(operation, &text)?;
    Ok(serde_json::to_value(snapshot).unwrap())
}

fn report_status(text: &str) {
    // Leave reason classification to wire::decode_rpc. Substrings in unrelated
    // metadata are not evidence of a rejection reason.
    for line in text.lines().map(str::trim).filter(|s| s.starts_with('[')) {
        let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        for row in rows {
            if row[1] != IMAGE || !(row[0] == "wrb.fr" || row[0] == "er") {
                continue;
            }
            let status = &row[5];
            let code = status[0]
                .as_u64()
                .or_else(|| status.as_u64())
                .filter(|n| *n <= 16);
            println!(
                "FLOW_IMAGE {}",
                json!({"rpcStatus":code, "publicCode":wire::public_error(status),
                "hasPayload":row[2].is_string(), "hasError":!status.is_null()})
            );
        }
    }
}

#[tokio::test]
#[ignore = "explicit FLOW_WEB_IMAGE_ACTION and original Flow account required; submit-one may spend credits"]
async fn flow_web_live_image_http_once() {
    let action = env::var("FLOW_WEB_IMAGE_ACTION").unwrap_or_default();
    assert!(matches!(action.as_str(), "quote" | "submit-one"));
    assert!(env::var_os("FLOW_WEB_LIVE_READONLY").is_none() || action == "quote");
    assert!(env::var("AI_GATEWAY_OBJECT_STORAGE_DRIVER").as_deref() == Ok("local"));
    let root = env::var_os("AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR").unwrap();
    assert!(Path::new(&root).is_absolute());
    let key = env::var("FLOW_WEB_LIVE_OBJECT_KEY").unwrap();
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "base_url":ORIGIN, "adapter":"flow_web_compatible", "api_key":"",
        "runtime_state_object_key":key
    }))
    .unwrap();
    let bytes = material(&payload).await.unwrap();
    let mut cookies = FlowCookies::from_bundle(&bytes).unwrap();
    let client = crate::http_client::builder()
        .redirect(rquest::redirect::Policy::none())
        .retry(rquest::retry::Policy::never())
        .timeout(Duration::from_secs(100))
        .build()
        .unwrap();
    let projects = inspect(&client, &mut cookies, FlowRead::Projects)
        .await
        .unwrap();
    let [project] = projects["projects"].as_array().unwrap().as_slice() else {
        panic!("A unique existing project is required")
    };
    assert!(projects["truncated"] == false);
    let id = project["id"].as_str().unwrap();
    let catalog = inspect(&client, &mut cookies, FlowRead::Models)
        .await
        .unwrap();
    let price = quote(&catalog, 10);
    println!(
        "FLOW_IMAGE {}",
        json!({"model":MODEL, "quote":price,
        "availableBefore":catalog["available"], "uniqueProject":true, "browser":false})
    );
    if action == "quote" {
        assert!(
            price.is_some(),
            "No enabled image quote within probe limits"
        );
        return;
    }
    let cap = env::var("FLOW_WEB_IMAGE_MAX_CREDITS")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    assert!(
        price.is_some_and(|cost| cost <= cap),
        "Missing/disabled model or quote exceeds budget"
    );
    let boot = open(&client, &mut cookies).await.unwrap();
    let submission = contract::SingleImage {
        project: id,
        prompt: PROMPT,
        seed: rand::thread_rng().gen_range(1..=2_147_483_646),
        batch: Uuid::new_v4(),
    };
    let form = submission.form(
        boot.at
            .as_deref()
            .filter(|s| !s.is_empty())
            .expect("Missing XSRF"),
    );
    let request = rpc_request(&client, &cookies, &boot, IMAGE, &format!("/project/{id}"))
        .unwrap()
        .body(form);

    // A repeated test invocation with this authorization must not issue a second POST.
    let nonce = Uuid::parse_str(&env::var("FLOW_WEB_IMAGE_RUN_ID").unwrap()).expect("run UUID");
    let evidence = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/provider-evidence");
    std::fs::create_dir_all(&evidence).unwrap();
    std::fs::File::create_new(evidence.join(format!("flow-web-image-{nonce}.attempt")))
        .expect("Image submission already attempted or could not record intent");
    println!(
        "FLOW_IMAGE {}",
        json!({"attempt":1, "count":1, "rpc":IMAGE, "aspect":"9:16"})
    );
    let Ok(response) = request.send().await else {
        panic!("Image delivery unknown; do not resubmit")
    };
    println!("FLOW_IMAGE {}", json!({"http":response.status().as_u16()}));
    let (text, headers) = body(response, 1024 * 1024).await.unwrap();
    report_status(&text);
    let result = submission.decode(&text);
    println!(
        "FLOW_IMAGE {}",
        json!({"imageRecord":result.is_ok(), "dimensions":result.as_ref().ok(),
        "errorCode":result.as_ref().err().and_then(|e| e.code.as_deref())})
    );
    cookies.receive(RPC, &headers).unwrap();
    let after = inspect(&client, &mut cookies, FlowRead::Credits)
        .await
        .unwrap();
    println!(
        "FLOW_IMAGE {}",
        json!({"availableAfter":after["available"]})
    );
    assert!(
        result.is_ok(),
        "No matching image record; do not automatically retry"
    );
}

#[test]
fn flow_web_image_probe_requires_an_affordable_enabled_quote() {
    let mut catalog = json!({"available":"1","families":[{
        "kind":"image","enabled":true,"variants":[{"id":MODEL,"credits":1}]
    }]});
    assert_eq!(quote(&catalog, 0), None);
    assert_eq!(quote(&catalog, 1), Some(1));
    catalog["available"] = json!("0");
    assert_eq!(quote(&catalog, 1), None);
    catalog["families"][0]["variants"][0]["credits"] = Value::Null;
    assert_eq!(quote(&catalog, 0), None);
    catalog["families"][0]["variants"][0]["credits"] = json!(0);
    assert_eq!(quote(&catalog, 0), Some(0));
    catalog["families"][0]["variants"] = json!([{"id":MODEL,"credits":0},{"id":MODEL,"credits":0}]);
    assert_eq!(quote(&catalog, 0), None);
    catalog["families"][0]["variants"] = json!([{"id":MODEL,"credits":0}]);
    catalog["families"][0]["enabled"] = json!(false);
    assert_eq!(quote(&catalog, 0), None);
}
