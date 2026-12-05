//! Instrument an actual MSVC linker subprocess without modifying any link arguments.

use std::env;
use std::fs;
use std::io;
use std::process::{self, Command};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn main() -> io::Result<()> {
    let linker = env::var_os("LAB_REAL_LINKER").expect("absolute linker path");
    let receipts = env::var_os("LAB_LINK_RECEIPTS").expect("round receipt directory");
    let epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let start = Instant::now();
    let status = Command::new(linker).args(env::args_os().skip(1)).status()?;
    let receipt = std::path::PathBuf::from(receipts).join(format!(
        "{}-{}.txt",
        process::id(),
        epoch.as_nanos()
    ));
    fs::write(
        receipt,
        format!("{} {}\n", epoch.as_nanos(), start.elapsed().as_nanos()),
    )?;
    process::exit(status.code().unwrap_or(1));
}
