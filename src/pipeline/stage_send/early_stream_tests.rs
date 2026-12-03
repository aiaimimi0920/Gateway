use super::*;
use futures::TryStreamExt;

const REJECTION: &[u8] = b"data:{\"type\":\"error\"}\n\n";

fn source(chunks: Vec<Bytes>) -> ByteStream {
    Box::pin(futures::stream::iter(chunks.into_iter().map(Ok)))
}

#[tokio::test]
async fn early_rejection_does_not_depend_on_transport_coalescing() {
    let tail = vec![b' '; PREFIX_LIMIT];
    let wire = Bytes::from([REJECTION, &tail].concat());
    for chunks in [
        vec![wire.clone()],
        vec![wire.slice(..5), wire.slice(5..)],
        vec![wire.slice(..REJECTION.len()), wire.slice(REJECTION.len()..)],
    ] {
        let Err(error) = check(source(chunks)).await else {
            panic!("expected an early rejection");
        };
        assert_eq!(error.message, "Upstream stream failed before output");
    }
}

#[tokio::test]
async fn observable_output_wins_over_a_later_same_chunk_error() {
    let wire = Bytes::from(
        [
            b"data:{\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n".as_slice(),
            REJECTION,
            &vec![b' '; PREFIX_LIMIT],
        ]
        .concat(),
    );
    let replayed: Vec<_> = check(source(vec![wire.clone()]))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(replayed, [wire]);
}

#[tokio::test]
async fn preflight_does_not_inspect_beyond_budget_or_reorder_handoff() {
    // Inside the prefix only a partial comment is visible. The error beyond
    // admission belongs to the stream consumer, not a new inference attempt.
    let comment = Bytes::from(vec![b':'; PREFIX_LIMIT]);
    let wire = Bytes::from([comment.as_ref(), b"\n\n", REJECTION].concat());
    for chunks in [
        vec![wire.clone()],
        vec![wire.slice(..7), wire.slice(7..)],
        vec![wire.slice(..PREFIX_LIMIT), wire.slice(PREFIX_LIMIT..)],
    ] {
        let replayed: Vec<_> = check(source(chunks.clone()))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(replayed, chunks);
    }
}

#[tokio::test]
async fn fragmented_bom_before_error_or_output_preserves_replay_and_rejection() {
    let err_wire = [b"\xef\xbb\xbf".as_slice(), REJECTION].concat();
    let err_chunks: Vec<_> = err_wire
        .iter()
        .map(|b| Bytes::copy_from_slice(&[*b]))
        .collect();
    let Err(error) = check(source(err_chunks)).await else {
        panic!("expected fragmented BOM + error rejection");
    };
    assert_eq!(error.message, "Upstream stream failed before output");

    let out_wire = Bytes::from(
        [
            b"\xef\xbb\xbf".as_slice(),
            b"data:{\"type\":\"ping\"}\n\n",
            b"data:{\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
        ]
        .concat(),
    );
    let out_chunks: Vec<_> = out_wire
        .iter()
        .map(|b| Bytes::copy_from_slice(&[*b]))
        .collect();
    let replayed: Vec<_> = check(source(out_chunks.clone()))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(replayed, out_chunks);
}

#[tokio::test]
async fn crlf_mixed_delimiters_and_empty_chunks_do_not_break_preflight() {
    let wire = b"data:{\"type\":\"ping\"}\r\n\r\ndata:{\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\r\n\n";
    let mut chunks = Vec::new();
    for b in wire {
        chunks.push(Bytes::new());
        chunks.push(Bytes::copy_from_slice(&[*b]));
    }
    let replayed: Vec<_> = check(source(chunks))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert!(replayed.iter().all(|c| !c.is_empty()));
    let flat: Vec<u8> = replayed.into_iter().flat_map(|c| c.to_vec()).collect();
    assert_eq!(flat.as_slice(), wire.as_slice());
}

#[tokio::test]
async fn exact_prefix_limit_boundary_distinguishes_eof_from_continuation() {
    let ping = b"data:{\"type\":\"ping\"}\n\n";
    let pad = vec![b':'; PREFIX_LIMIT - ping.len() - 2];
    let exact = Bytes::from([ping.as_slice(), pad.as_slice(), b"\n\n"].concat());
    assert_eq!(exact.len(), PREFIX_LIMIT);
    let Err(eof_err) = check(source(vec![exact.clone()])).await else {
        panic!("expected EOF before output at exact limit");
    };
    assert_eq!(eof_err.message, "Upstream stream ended before output");

    let tail = Bytes::from_static(REJECTION);
    let replayed: Vec<_> = check(source(vec![exact.clone(), tail.clone()]))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(replayed, [exact, tail]);
}

#[tokio::test]
async fn mid_preflight_cancellation_drops_underlying_stream_immediately() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct DropProbe(Arc<AtomicUsize>);
    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let drops = Arc::new(AtomicUsize::new(0));
    let probe = DropProbe(Arc::clone(&drops));
    let pending: ByteStream = Box::pin(futures::stream::unfold(Some(probe), |probe| async move {
        let _keep = probe;
        std::future::pending::<Option<(Result<Bytes, StreamError<rquest::Error>>, Option<DropProbe>)>>().await
    }));
    {
        let future = check(pending);
        tokio::pin!(future);
        tokio::select! {
            biased;
            _ = &mut future => panic!("pending stream should not complete"),
            _ = tokio::task::yield_now() => {}
        }
        assert_eq!(drops.load(Ordering::SeqCst), 0);
    }
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn pre_output_sse_group_capability_refusal_classifies_as_provider_fallback() {
    let frame = Bytes::from_static(
        b"event: error\ndata: {\"error\":{\"message\":\"Image generation is not enabled for this group\",\"type\":\"permission_error\"}}\n\n",
    );
    let Err(error) = check(source(vec![frame])).await else {
        panic!("expected pre-output capability rejection");
    };
    assert_eq!(
        error.code.as_deref(),
        Some("provider_capability_unsupported")
    );
    assert!(error.should_fallback());
    assert!(crate::error::is_explicit_admission_rejection(&error));
}

#[tokio::test]
async fn pre_output_ttft_timeout_drops_hung_stream_and_triggers_provider_fallback() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    struct DropCounter(Arc<AtomicUsize>);
    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let drops = Arc::new(AtomicUsize::new(0));
    let guard = DropCounter(Arc::clone(&drops));
    let hung: ByteStream = Box::pin(futures::stream::unfold(Some(guard), |guard| async move {
        let _keep = guard;
        std::future::pending::<
            Option<(
                Result<Bytes, StreamError<rquest::Error>>,
                Option<DropCounter>,
            )>,
        >()
        .await
    }));

    let Err(error) = check_with_ttft_failover(hung, Some(Duration::from_millis(25))).await else {
        panic!("expected pre-handoff TTFT timeout error");
    };
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(error.code.as_deref(), Some("upstream_stream_ttft_timeout"));
    assert_eq!(error.http_status, Some(504));
    assert!(!error.retryable);
    assert!(error.should_fallback());
}
