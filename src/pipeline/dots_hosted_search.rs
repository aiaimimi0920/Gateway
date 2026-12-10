//! Owner of authorization and accounting for Dots' public search sub-requests.
use super::{lifecycle, PipelineContext, PipelineOutput};
use crate::{
    protocol::{canonical::EndpointKind, search_api::normalize_search},
    state::AppState,
    upstream::dots::search::Executor,
};
use futures::future::BoxFuture;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc};

pub(super) fn executor(ctx: &PipelineContext, state: &Arc<AppState>) -> Option<Executor> {
    if ctx.canonical_req.endpoint_kind != EndpointKind::Responses
        || !crate::protocol::dots::web_search::wants_live(&ctx.canonical_req)
        || ctx
            .canonical_req
            .tool_choice
            .as_ref()
            .is_some_and(|choice| choice == "none")
        || super::cpa_scope::caller_scope(ctx).is_empty()
    {
        return None;
    }
    let caller = Arc::new(Caller {
        state: state.clone(),
        bearer: ctx.bearer_token.clone(),
        group: ctx.account_group_id.clone(),
        // These routing constraints have already crossed the public header trust
        // boundary. Never propagate native wire, the parent Dots token or model.
        headers: [
            "x-api-key",
            "x-credential-ref",
            "x-neuro-user",
            "x-neuro-cred-source",
            "x-project-id",
        ]
        .into_iter()
        .filter_map(|key| {
            ctx.request_headers
                .get(key)
                .map(|value| (key.into(), value.clone()))
        })
        .collect(),
    });
    Some(Arc::new(move |query| search(caller.clone(), query)))
}

struct Caller {
    state: Arc<AppState>,
    bearer: Option<String>,
    group: Option<String>,
    headers: HashMap<String, String>,
}

// Erase the recursive future: the full pipeline owns this sub-request, but a
// Search request cannot itself attach a Dots executor.
fn search(caller: Arc<Caller>, query: String) -> BoxFuture<'static, Option<Value>> {
    Box::pin(async move {
        let req = normalize_search(json!({"model":"search","query":query})).ok()?;
        let mut ctx = PipelineContext::new(req, caller.bearer.clone());
        ctx.request_headers = caller.headers.clone();
        ctx.account_group_id = caller.group.clone();
        match lifecycle::run_hosted_search(ctx, &caller.state)
            .await
            .ok()?
        {
            PipelineOutput::Json(result) => Some(result),
            _ => None,
        }
    })
}
