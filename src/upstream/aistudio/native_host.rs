//! Private one-shot entrypoint. SpiderMonkey never initializes in the serving process.
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value};
use std::borrow::Cow;
use std::io::{self, Read, Write};

use gateway_aistudio_waa::ProofError;

mod images;

const INPUT_LIMIT: usize = 12 << 20;
const OUTPUT_LIMIT: usize = 64 << 10;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input<'a> {
    #[serde(borrow)]
    challenge: &'a RawValue,
    #[serde(borrow)]
    profile: &'a RawValue,
    #[serde(borrow)]
    interpreter: Cow<'a, str>,
    #[serde(borrow)]
    prompt: Cow<'a, str>,
}

fn read_input(reader: impl Read) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(INPUT_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > INPUT_LIMIT {
        return None;
    }
    // Validate the envelope before starting the engine. The runtime owns the two
    // nested, version-specific schemas. Do not copy or print either object.
    let input: Input<'_> = serde_json::from_slice(&bytes).ok()?;
    if !input.challenge.get().starts_with('[')
        || !input.profile.get().starts_with('{')
        || !(1..=2 << 20).contains(&input.interpreter.len())
        || !(1..=9 << 20).contains(&input.prompt.len())
    {
        return None;
    }
    Some(bytes)
}

/// Exit 0 with a proof, 1 on a runtime failure (with `timedOut` on the local
/// deadline) and 2 when this build cannot run the engine at all.
fn reply(
    input: impl Read,
    linked: bool,
    run: impl FnOnce(&[u8]) -> Result<String, ProofError>,
) -> (i32, Value) {
    let failed = || (1, json!({"ok":false}));
    let Some(bytes) = read_input(input) else {
        return failed();
    };
    if !linked {
        return (2, json!({"ok":false}));
    }
    match run(&bytes) {
        Ok(proof) if proof.starts_with('!') && proof.len() <= OUTPUT_LIMIT => {
            (0, json!({"ok":true,"proof":proof}))
        }
        Err(ProofError::TimedOut) => (1, json!({"ok":false,"timedOut":true})),
        _ => failed(),
    }
}

#[doc(hidden)]
pub fn run_isolated_host() -> ! {
    let run = |bytes: &[u8]| gateway_aistudio_waa::run_proof(bytes, &images::check);
    let linked = gateway_aistudio_waa::runtime_linked();
    let (status, response) = reply(io::stdin().lock(), linked, run);
    let mut out = io::stdout().lock();
    let written = serde_json::to_writer(&mut out, &response).is_ok() && out.flush().is_ok();
    std::process::exit(if written { status } else { 1 });
}

#[cfg(test)]
mod tests;
