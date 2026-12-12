//! Trusted protocol completion is recognized only when the PUBLIC terminal frame is yielded.
use super::*;
use crate::{
    pipeline::request_budget::RequestBudget,
    protocol::stream_error::{ProtocolStreamError, StreamError},
};
use futures::{stream, StreamExt};
use std::sync::Mutex;

const DONE: &[u8] = b"data: [DONE]\n\n";
fn terminal(bytes: &Bytes) -> bool {
    bytes.as_ref() == DONE
}

#[tokio::test(start_paused = true)]
async fn validated_terminal_settles_once_before_a_delayed_eof_poll() {
    let budget = RequestBudget::new(1, std::time::Duration::from_secs(5));
    let source = stream::iter([Ok::<_, StreamError<std::io::Error>>(Bytes::from_static(
        DONE,
    ))])
    .chain(stream::pending());
    let result = Arc::new(Mutex::new(Vec::new()));
    let recorded = result.clone();
    let mut tracked =
        TrackedStream::new_with_error(budget.constrain_stream(source), move |metrics, ok| {
            recorded
                .lock()
                .unwrap()
                .push((metrics.termination, ok, metrics.total_bytes));
        })
        .with_validated_terminal_frame(terminal);
    assert_eq!(tracked.next().await.unwrap().unwrap().as_ref(), DONE);
    tokio::time::advance(std::time::Duration::from_secs(10)).await;
    assert!(tracked.next().await.is_none());
    drop(tracked);
    assert_eq!(
        *result.lock().unwrap(),
        [(Some(StreamTermination::Completed), true, DONE.len() as u64)]
    );
}

#[tokio::test]
async fn pending_final_frame_and_preterminal_error_never_settle_success() {
    for failed in [false, true] {
        let result = Arc::new(Mutex::new(None));
        let recorded = result.clone();
        let source = stream::once(async move {
            if failed {
                Err(StreamError::<std::io::Error>::Protocol(
                    ProtocolStreamError::invalid_data("fixture"),
                ))
            } else {
                futures::future::pending::<()>().await;
                Ok(Bytes::from_static(DONE))
            }
        });
        let mut tracked = TrackedStream::new_with_error(source, move |metrics, ok| {
            *recorded.lock().unwrap() = Some((metrics.termination, ok));
        })
        .with_validated_terminal_frame(terminal);
        if failed {
            assert!(tracked.next().await.unwrap().is_err());
        } else {
            assert!(futures::poll!(tracked.next()).is_pending());
        }
        drop(tracked);
        assert_eq!(
            *result.lock().unwrap(),
            Some((
                Some(if failed {
                    StreamTermination::Interrupted
                } else {
                    StreamTermination::Cancelled
                }),
                false
            ))
        );
    }
}
