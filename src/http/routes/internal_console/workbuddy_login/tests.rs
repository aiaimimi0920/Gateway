use super::*;
use crate::{
    console::{ConsoleConfig, ConsoleConfigValues, RouteConfigRuntime},
    protocol::workbuddy::{login::ORIGIN, Region},
};
use axum::{
    extract::Query,
    http::{Method, StatusCode},
};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
#[path = "../../../../../tests/console_contract_support/mod.rs"]
mod support;

async fn local(region: Region) -> (Arc<AppState>, ConsoleConfig) {
    let root = std::env::temp_dir().join(format!("workbuddy-login-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let routes = root.join("routes.yaml");
    let doc = json!({"providers":[{"id":"custom","preset":region.id(),"base_url":region.base(),"explicit_credentials_only":true,"credentials":[]},
        {"id":"second","base_url":"https://example.invalid","api_key":"unrelated-secret"}]});
    std::fs::write(&routes, serde_yaml::to_string(&doc).unwrap()).unwrap();
    let config = ConsoleConfig::from_values(ConsoleConfigValues {
        state_dir: Some(root.join("state")),
        routes_file: Some(routes),
        ..Default::default()
    })
    .unwrap();
    let runtime = Arc::new(RouteConfigRuntime::new_local(&config).unwrap());
    runtime.recover_startup().await.unwrap();
    let mut state = support::build_state(runtime.route_config().clone(), Some(runtime));
    Arc::get_mut(&mut state).unwrap().config.storage_mode =
        crate::config::GatewayStorageMode::Local;
    state.redis_pool.close();
    (state, config)
}
type Args = Query<HashMap<String, String>>;
async fn peer(region: Region, identity: Arc<AtomicUsize>) -> (String, tokio::task::JoinHandle<()>) {
    let (platform, host, path) = match region {
        Region::Cn => ("workbuddy", "www.workbuddy.cn", "/v2/plugin/account"),
        Region::Global => (
            "workbuddy-ai",
            "www.workbuddy.ai",
            "/v2/plugin/login/account",
        ),
    };
    let count = Arc::new(AtomicUsize::new(0));
    let app=Router::new()
        .route("/v2/plugin/auth/state",post(move |args:Args,h:HeaderMap,Json(body):Json<Value>|async move{
            assert_eq!(args["platform"],platform);assert_eq!(body,json!({}));assert!(!h.contains_key("authorization"));assert_eq!(h["x-domain"],host);
            Json(json!({"code":0,"data":{"state":"synthetic/code","authUrl":format!("https://{host}/login?platform={platform}&state=synthetic%2Fcode")}}))
        }))
        .route("/v2/plugin/auth/token",get(move|args:Args,h:HeaderMap|async move{
            assert_eq!(args["state"],"synthetic/code");assert!(!h.contains_key("authorization"));
            if count.fetch_add(1,Ordering::SeqCst)==0{return Json(json!({"code":11217}));}
            Json(json!({"code":0,"data":{"accessToken":"synthetic-access","refreshToken":"must-discard","domain":host}}))
        }))
        .route(path,get(move|args:Args,h:HeaderMap|async move{
            assert_eq!(h["authorization"],"Bearer synthetic-access");
            assert_eq!(h["x-domain"],host);
            if region==Region::Cn{assert!(args.is_empty());}else{assert_eq!(args["state"],"synthetic/code");}
            let id=identity.load(Ordering::SeqCst);
            Json(json!({"code":0,"data":{"uid":format!("user-{id}"),"nickname":"示例账号"}}))
        }))
        .route("/v3/config",get(|h:HeaderMap|async move{
            assert_eq!(h["authorization"],"Bearer synthetic-access");assert_eq!(h["x-user-id"],"user-0");
            Json(json!({"code":0,"data":{"models":[{"id":"model-a"}]}}))
        }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    (
        origin,
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() }),
    )
}

async fn call(state: &Arc<AppState>, path: &str, body: Value, grant: Option<&str>) -> Value {
    let method = if body.is_null() {
        Method::GET
    } else {
        Method::POST
    };
    let response = support::send_console_json(state, method, path, body, grant, None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let v = support::parse_json(response).await;
    for secret in [
        "synthetic-access",
        "must-discard",
        "unrelated-secret",
        "user-0",
    ] {
        assert!(!v.to_string().contains(secret));
    }
    if path != ROOT {
        assert!(v["session"].get("authorizationUrl").is_none());
    }
    v["session"].clone()
}
async fn wait(state: &Arc<AppState>, path: &str, expected: &str) -> Value {
    tokio::time::timeout(Duration::from_secs(16), async {
        loop {
            let view = call(state, path, Value::Null, None).await;
            if view["status"] == expected {
                return view;
            }
            assert!(
                matches!(view["status"].as_str(), Some("waiting_user" | "importing")),
                "{view}"
            );
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    })
    .await
    .unwrap()
}

async fn run(region: Region) {
    let (state, config) = local(region).await;
    let grant = support::grant_console_secret_access(&state).await;
    let identity = Arc::new(AtomicUsize::new(0));
    let (origin, server) = peer(region, identity.clone()).await;
    ORIGIN.scope(origin,async{
        let rev=state.route_config.snapshot().revision().id().to_owned();
        let body=json!({"providerId":"custom","expectedRevision":rev});
        let action=json!({"expectedRevision":rev});
        assert_ne!(support::send_console_json(&state,Method::POST,ROOT,body.clone(),None,None).await.status(),StatusCode::OK);
        let view=call(&state,ROOT,body.clone(),Some(&grant)).await;
        assert!(view["authorizationUrl"].is_string());
        let id=view["id"].as_str().unwrap();
        assert!(state.lifecycle.workbuddy_login.owned(id,"other").is_err());
        let path=format!("{ROOT}/{id}");
        let cancelled=call(&state,&format!("{path}/cancel"),action.clone(),Some(&grant)).await;
        assert_eq!(cancelled["status"],"cancelled");
        let view=call(&state,ROOT,body,Some(&grant)).await;
        let path=format!("{ROOT}/{}",view["id"].as_str().unwrap());
        let ready=wait(&state,&path,"ready").await;
        assert_eq!(ready["accountName"],"示例账号");
        assert_eq!(ready["modelCount"],1);
        assert!(state.route_config.snapshot().document().providers[0].credentials.is_empty());
        let import=format!("{path}/import");
        assert_ne!(support::send_console_json(&state,Method::POST,&import,action.clone(),None,None).await.status(),StatusCode::OK);
        call(&state,&import,action.clone(),Some(&grant)).await;
        let success=wait(&state,&path,"succeeded").await;
        assert_eq!(call(&state,&import,action,Some(&grant)).await,success);
        let reopened=RouteConfigRuntime::new_local(&config).unwrap();
        reopened.recover_startup().await.unwrap();
        let snap=reopened.route_config().snapshot();
        assert_eq!(snap.document().providers[1].api_key,"unrelated-secret");
        let saved=&snap.document().providers[0].credentials[0];
        let key=saved.api_key.as_ref().unwrap();
        assert!(key.contains("synthetic-access") && !key.contains("must-discard"));
        assert_eq!(saved.id.as_deref(),success["credentialId"].as_str());
        assert!(saved.refresh_token.is_none());
        assert_eq!(saved.supported_models,["model-a"]);
        assert_eq!(saved.model_catalog.as_ref().unwrap().source_url,region.source());
        identity.store(1,Ordering::SeqCst);
        let second=call(&state,ROOT,json!({"providerId":"custom","credentialId":saved.id,"expectedRevision":success["savedRevision"]}),Some(&grant)).await;
        let path=format!("{ROOT}/{}",second["id"].as_str().unwrap());
        assert_eq!(wait(&state,&path,"failed").await["errorCode"],"workbuddy_login_identity_mismatch");
        assert_eq!(state.route_config.snapshot().revision().id(),success["savedRevision"].as_str().unwrap());
    }).await;
    state.lifecycle.workbuddy_login.join().await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
#[tokio::test]
async fn workbuddy_login_cn() {
    run(Region::Cn).await;
}
#[tokio::test]
async fn workbuddy_login_global() {
    run(Region::Global).await;
}
