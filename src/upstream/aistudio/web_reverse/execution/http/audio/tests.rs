use super::*;
use tokio::io::{duplex, repeat, sink};
use tokio::time::timeout;

#[test]
fn encoder_discovery_requires_a_trusted_absolute_file() {
    let executable = std::env::current_exe().unwrap();
    assert_eq!(
        find_encoder(Some(executable.clone()), None),
        Some(executable.clone())
    );
    for path in [
        PathBuf::new(),
        PathBuf::from("ffmpeg"),
        executable.parent().unwrap().to_path_buf(),
    ] {
        assert_eq!(find_encoder(Some(path), None), None);
    }
    let relative = std::env::join_paths([".", "runtime", ""]).unwrap();
    assert_eq!(find_encoder(None, Some(relative)), None);
}

#[tokio::test]
async fn a_short_pcm_write_rejects_even_nonempty_encoder_output() {
    let (stdin, peer) = duplex(1);
    drop(peer);
    let result = exchange_pcm(stdin, &b"prefix"[..], b"audio").await;
    assert_eq!(result, Err(ENCODE_FAILED));
}

#[tokio::test]
async fn oversized_output_cancels_a_blocked_pcm_writer() {
    let (stdin, _blocked_peer) = duplex(1);
    let result = timeout(
        Duration::from_secs(5),
        exchange_pcm(stdin, repeat(1), b"audio"),
    )
    .await
    .expect("over-limit output must not wait for the other pipe");
    assert_eq!(result, Err(ENCODE_FAILED));
    assert_eq!(
        exchange_pcm(sink(), &b""[..], b"audio").await,
        Err(ENCODE_FAILED)
    );
}

#[tokio::test]
async fn encoder_pipes_make_progress_both_ways_and_signal_input_eof() {
    let (stdin, mut input) = duplex(1);
    let (mut output, stdout) = duplex(1);
    let fixture = async move {
        output.write_all(b"prefix").await.unwrap();
        let mut pcm = Vec::new();
        input.read_to_end(&mut pcm).await.unwrap();
        assert_eq!(pcm, b"audio");
        output.write_all(b"tail").await.unwrap();
    };
    let result = timeout(Duration::from_secs(5), async {
        tokio::join!(exchange_pcm(stdin, stdout, b"audio"), fixture).0
    })
    .await
    .expect("pipes must be serviced concurrently");
    assert_eq!(result.unwrap(), b"prefixtail");
}
