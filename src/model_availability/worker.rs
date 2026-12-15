use super::{storage, Evidence};
use crate::{
    pipeline::{run_availability_probe, PipelineOutput},
    state::{AppState, GatewayShutdownHandle},
};
use futures::StreamExt;
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
use tokio::{
    task::JoinSet,
    time::{sleep, timeout},
};

const MAX_CONCURRENT: usize = 2;

pub(crate) async fn worker(weak: Weak<AppState>, stop: GatewayShutdownHandle) {
    let mut tasks = JoinSet::new();
    let mut delay = Duration::from_secs(8);
    loop {
        tokio::select! {
            biased;
            _ = stop.wait() => break,
            result = tasks.join_next(), if !tasks.is_empty() => {
                if let Some(Err(e)) = result { tracing::warn!(panic=e.is_panic(),"availability task interrupted"); }
                continue;
            }
            _ = sleep(delay), if tasks.len()<MAX_CONCURRENT => {}
        }
        let Some(state) = weak.upgrade() else { break };
        let Some(local) = &state.local_runtime else {
            break;
        };
        if state.lifecycle.is_draining() {
            break;
        }
        // Under interactive load only one slot can be used, with a slower launch rate.
        let busy = state.lifecycle.active_requests() > 0;
        delay = Duration::from_secs(if busy { 5 } else { 1 });
        if busy && !tasks.is_empty() {
            continue;
        }
        let route = state.route_config.snapshot();
        match storage::claim(local, &route).await {
            Ok(Some(ticket)) => {
                tasks.spawn(Box::pin(check(state, ticket)));
            }
            Ok(None) => delay = Duration::from_secs(5),
            Err(error) => {
                tracing::warn!(%error,"cannot claim model availability test");
                delay = Duration::from_secs(30);
            }
        }
    }
    while let Some(result) = tasks.join_next().await {
        if result.is_err() {
            tracing::warn!("availability task interrupted at shutdown");
        }
    }
}

async fn check(state: Arc<AppState>, ticket: storage::Ticket) {
    let Some(local) = &state.local_runtime else {
        return;
    };
    let route = state.route_config.snapshot();
    let outcome = if !route.availability_catalog().contains(&ticket.id) {
        None
    } else {
        tokio::select! {
            biased;
            _ = state.shutdown.wait() => None,
            result = timeout(Duration::from_secs(180),Box::pin(probe(&state,&ticket.id))) => {
                (!state.shutdown.is_requested()).then_some(result.unwrap_or((false,false)))
            }
        }
    };
    if let Err(error) = storage::finish(
        local,
        &ticket.id,
        ticket.started,
        Some(&ticket.token),
        outcome,
    )
    .await
    {
        tracing::warn!(%error,"cannot persist model availability result");
    }
}

async fn probe(state: &Arc<AppState>, id: &str) -> (bool, bool) {
    let evidence = Evidence::default();
    match Box::pin(run_availability_probe(state, id, evidence.clone())).await {
        Ok(PipelineOutput::Sse(mut stream)) => {
            while let Some(chunk) = stream.next().await {
                if chunk.is_err() {
                    return (false, false);
                }
            }
        }
        Ok(PipelineOutput::Json(_)) => {}
        _ => return (false, false),
    }
    evidence.result()
}
