use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn mock_h2_connection(io: crate::dial::Io) -> Result<Connection> {
    let (activity, receiver) = watch::channel((0, Instant::now()));
    let (sender, conn) = http2::Builder::new(TokioExecutor)
        .options(wire::options())
        .handshake(io)
        .await
        .map_err(|_| Error::Network)?;
    let driver = tokio::spawn(async move {
        tokio::select! { _ = conn => {}, _ = idle(receiver) => {} }
    });
    Ok(Connection {
        sender: Sender::H2(sender),
        driver,
        activity,
    })
}

#[tokio::test]
async fn concurrent_cold_h2_requests_coalesce_to_single_handshake() {
    let pool = Arc::new(Pool::default());
    let permits = admission();
    let dials = Arc::new(AtomicUsize::new(0));
    let origin: Uri = "https://coalesce.example:443/v1/messages".parse().unwrap();

    let mut tasks = Vec::new();
    for _ in 0..8 {
        let pool = Arc::clone(&pool);
        let permits = Arc::clone(&permits);
        let dials = Arc::clone(&dials);
        let origin = origin.clone();
        tasks.push(tokio::spawn(async move {
            let permit = permits.try_acquire_owned().unwrap();
            let req = Request::builder()
                .method(http::Method::POST)
                .uri(origin.clone())
                .body(rquest::Body::from("hello"))
                .unwrap();
            let (resp, _lease) = pool
                .send_with(&origin, req, Profile::Cpa, permit, || {
                    let dials = Arc::clone(&dials);
                    async move {
                        dials.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(40)).await;
                        let (client_io, server_io) = tokio::io::duplex(64 * 1024);
                        tokio::spawn(async move {
                            let mut h2_srv = ::http2::server::handshake(server_io).await.unwrap();
                            while let Some(Ok((_req, mut respond))) = h2_srv.accept().await {
                                let response =
                                    http::Response::builder().status(200).body(()).unwrap();
                                let mut send = respond.send_response(response, false).unwrap();
                                send.send_data(bytes::Bytes::from_static(b"ok"), true)
                                    .unwrap();
                            }
                        });
                        mock_h2_connection(Box::new(client_io)).await
                    }
                })
                .await
                .unwrap();
            assert_eq!(resp.status().as_u16(), 200);
        }));
    }

    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    assert!(pool.state.lock().unwrap().connecting.is_empty());
}

#[tokio::test]
async fn failed_or_cancelled_handshake_cleans_up_inflight_and_wakes_waiters() {
    assert_eq!(IDLE_POOL_TIMEOUT, Duration::from_secs(25));
    let pool = Arc::new(Pool::default());
    let permits = admission();
    let dials = Arc::new(AtomicUsize::new(0));
    let origin: Uri = "https://recover.example:443/v1/messages".parse().unwrap();

    let p1 = Arc::clone(&pool);
    let perm1 = permits.clone().try_acquire_owned().unwrap();
    let d1 = Arc::clone(&dials);
    let o1 = origin.clone();
    // Leader cancels mid-handshake after 20ms.
    let leader = tokio::spawn(async move {
        let req = Request::builder()
            .uri(o1.clone())
            .body(rquest::Body::default())
            .unwrap();
        let _ = tokio::time::timeout(
            Duration::from_millis(20),
            p1.send_with(&o1, req, Profile::Cpa, perm1, || {
                let d1 = Arc::clone(&d1);
                async move {
                    d1.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    Err(Error::Network)
                }
            }),
        )
        .await;
    });

    tokio::time::sleep(Duration::from_millis(5)).await;
    let p2 = Arc::clone(&pool);
    let perm2 = permits.try_acquire_owned().unwrap();
    let d2 = Arc::clone(&dials);
    let o2 = origin.clone();
    let waiter = tokio::spawn(async move {
        let req = Request::builder()
            .uri(o2.clone())
            .body(rquest::Body::default())
            .unwrap();
        p2.send_with(&o2, req, Profile::Cpa, perm2, || {
            let d2 = Arc::clone(&d2);
            async move {
                d2.fetch_add(1, Ordering::SeqCst);
                let (client_io, server_io) = tokio::io::duplex(64 * 1024);
                tokio::spawn(async move {
                    let mut h2_srv = ::http2::server::handshake(server_io).await.unwrap();
                    while let Some(Ok((_req, mut respond))) = h2_srv.accept().await {
                        let response = http::Response::builder().status(200).body(()).unwrap();
                        respond.send_response(response, true).unwrap();
                    }
                });
                mock_h2_connection(Box::new(client_io)).await
            }
        })
        .await
    });

    leader.await.unwrap();
    let (resp, _lease) = tokio::time::timeout(Duration::from_secs(2), waiter)
        .await
        .expect("waiter must wake after leader cancellation")
        .unwrap()
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    assert_eq!(dials.load(Ordering::SeqCst), 2);
    assert!(pool.state.lock().unwrap().connecting.is_empty());
}
