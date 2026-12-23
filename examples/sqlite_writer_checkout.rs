//! Isolate SQLx worker handoffs, without filesystem, HTTP or provider work.
//! Run in a quiet environment, not alongside the full ingress benchmark.
use sqlx::sqlite::SqlitePoolOptions;
use std::time::{Duration, Instant};

const COUNT: usize = 8192;

fn percentiles(mut ns: Vec<u128>) -> [u128; 3] {
    ns.sort_unstable();
    [50, 95, 99].map(|p| ns[(ns.len() * p).div_ceil(100) - 1])
}

async fn measure(workers: usize, ping: bool) -> sqlx::Result<()> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .test_before_acquire(ping)
        .acquire_timeout(Duration::from_secs(10))
        .connect("sqlite::memory:")
        .await?;
    sqlx::raw_sql("CREATE TABLE counter(n INTEGER NOT NULL); INSERT INTO counter VALUES (0)")
        .execute(&pool)
        .await?;
    for _ in 0..128 {
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("UPDATE counter SET n=n+1")
            .execute(&mut *tx)
            .await?;
        tx.rollback().await?;
    }
    let mut tasks = Vec::new();
    let start = Instant::now();
    for _ in 0..workers {
        let pool = pool.clone();
        tasks.push(tokio::spawn(async move {
            use sqlx::Connection;
            let mut waits = Vec::with_capacity(COUNT / workers);
            for _ in 0..COUNT / workers {
                let begin = Instant::now();
                let mut conn = pool.acquire().await?;
                waits.push(begin.elapsed().as_nanos());
                let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
                sqlx::query("UPDATE counter SET n=n+1")
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
            }
            Ok::<_, sqlx::Error>(waits)
        }));
    }
    let mut ns = Vec::with_capacity(COUNT);
    for task in tasks {
        ns.extend(task.await.expect("writer task failed")?);
    }
    let elapsed = start.elapsed();
    let committed: i64 = sqlx::query_scalar("SELECT n FROM counter")
        .fetch_one(&pool)
        .await?;
    assert_eq!(committed, COUNT as i64);
    assert_eq!(ns.len(), COUNT);
    pool.close().await;
    let [p50, p95, p99] = percentiles(ns);
    println!(
        "{workers},{ping},{committed},{p50},{p95},{p99},{:.1}",
        COUNT as f64 / elapsed.as_secs_f64()
    );
    Ok(())
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> sqlx::Result<()> {
    println!("workers,ping,commits,acquire_p50_ns,acquire_p95_ns,acquire_p99_ns,commits_per_s");
    for workers in [1, 8] {
        for order in ["AA", "AB", "BA", "AB", "BA", "AB"] {
            for side in order.bytes() {
                measure(workers, side == b'A').await?;
            }
        }
    }
    Ok(())
}
