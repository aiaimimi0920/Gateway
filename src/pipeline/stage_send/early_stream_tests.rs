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
