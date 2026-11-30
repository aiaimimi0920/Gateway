//! One lazy, bounded credential-free egress probe worker; never borrow upstream authentication/cookies.
use super::*;
use crate::state::AppState;
use std::{sync::Arc, time::Duration};

const TARGETS: [&str; 2] = [
    "https://www.gstatic.com/generate_204",
    "https://cp.cloudflare.com/generate_204",
];

pub(crate) fn schedule(state: &Arc<AppState>) {
    let runtime = &state.lifecycle.model_circuits;
    let mut network = runtime.network.lock();
    if network.started || state.shutdown.is_requested() {
        return;
    }
    let weak = Arc::downgrade(state);
    let shutdown = state.shutdown.clone();
    let wake = runtime.wake.clone();
    let accepted = state.lifecycle.background_tasks.spawn(
        crate::runtime::background_tasks::Worker::NetworkProbe,
        &state.shutdown,
        async move {
            let client = match crate::http_client::builder()
                .timeout(Duration::from_secs(4))
                .redirect(rquest::redirect::Policy::none())
                .build()
            {
                Ok(client) => client,
                Err(_) => {
                    if let Some(state) = weak.upgrade() {
                        let mut network = state.lifecycle.model_circuits.network.lock();
                        network.enabled = false;
                        network.started = false;
                        network.checking = false;
                        network.unstable = false;
                        network.baseline.clear();
                    }
                    tracing::error!("Cannot construct egress probe client");
                    return;
                }
            };
            loop {
                if shutdown.is_requested() {
                    return;
                }
                let notified = wake.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                let Some(state) = weak.upgrade() else {
                    return;
                };
                if let Some(epoch) = state.lifecycle.model_circuits.network_probe_due() {
                    let reachable = tokio::select! {
                        biased;
                        _ = shutdown.wait() => return,
                        result = probe(&client, &TARGETS) => result,
                    };
                    let result = health_control::complete_probe(&state, epoch, reachable).await;
                    if result.is_err() {
                        // Keep the incident active and retry recovery, including partial storage failures.
                        state
                            .lifecycle
                            .model_circuits
                            .network
                            .lock()
                            .probe_in_flight = false;
                        tracing::warn!(
                            "Egress recovery could not confirm health rollback; it will retry"
                        );
                        drop(state);
                        tokio::select! {
                            biased;
                            _ = shutdown.wait() => return,
                            _ = &mut notified => {},
                            _ = tokio::time::sleep(Duration::from_secs(15)) => {},
                        }
                        continue;
                    }
                    tracing::info!(reachable, epoch, "Gateway egress network probe completed");
                    continue;
                }
                let wait_duration = state.lifecycle.model_circuits.network_probe_wait();
                drop(state);
                match wait_duration {
                    Some(delay) => {
                        tokio::select! {
                            biased;
                            _ = shutdown.wait() => return,
                            _ = &mut notified => {},
                            _ = tokio::time::sleep(delay) => {},
                        }
                    }
                    None => {
                        tokio::select! {
                            biased;
                            _ = shutdown.wait() => return,
                            _ = &mut notified => {},
                        }
                    }
                }
            }
        },
    );
    // Admission and the business started flag share the network lock, including restart races.
    if accepted {
        network.started = true;
        network.enabled = true;
    }
}

pub(super) async fn probe(client: &rquest::Client, targets: &[&str]) -> bool {
    // Fixed HTTPS targets in production; tests use loopback. Do not follow redirects or read bodies.
    let results = futures::future::join_all(targets.iter().take(2).map(|url| async move {
        client
            .get(*url)
            .send()
            .await
            .is_ok_and(|response| response.status().is_success())
    }))
    .await;
    results.into_iter().any(|reachable| reachable)
}
