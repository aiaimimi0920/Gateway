//! Compile twice with identical optimization; pass --cfg use_mimalloc and the
//! already locked mimalloc rlib only for the candidate. A component benchmark,
//! not an end-to-end throughput measurement.
#[cfg(use_mimalloc)]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let start = std::time::Instant::now();
    let checksum: usize = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                scope.spawn(move || {
                    let mut slots = vec![Vec::<u8>::new(); 256];
                    for n in 0..250_000usize {
                        let len = 96 + (n * 317 + worker * 113) % 4096;
                        slots[n % 256] = vec![std::hint::black_box(n as u8); len];
                        std::hint::black_box(&slots);
                    }
                    slots
                        .iter()
                        .map(|v| v.len() + usize::from(v[0]))
                        .sum::<usize>()
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).sum()
    });
    println!("{} {checksum}", start.elapsed().as_micros());
}
