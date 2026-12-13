//! Rust port of upstream `AIStudio2API/internal/waa` (MIT, pinned revision
//! `9b694a6b7c6439db1767a577994dfcc87a3cf588`) and `GatewayStudioRunV1`.
//!
//! Runs BotGuard's WAA interpreter inside an embedded Firefox 152 SpiderMonkey
//! context on a dedicated OS thread. SpiderMonkey is linked only when the
//! prebuilt MSVC archives from `spidermonkey.lock.json` are present; otherwise
//! `runtime_linked()` reports `false` and `run_proof` fails cleanly.

#[cfg(test)]
#[path = "../build_policy.rs"]
mod build_policy;
mod event_loop;
mod ffi;
mod host;
mod image_loader;
mod input;
mod mozjs;
mod runtime;
mod web_helpers;

#[cfg(test)]
mod tests;

pub use input::interpreter_hash;

/// Outcome of a failed [`run_proof`] invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProofError {
    Failed,
    TimedOut,
}

/// Reports whether SpiderMonkey static libraries were linked into this binary.
pub const fn runtime_linked() -> bool {
    !cfg!(waa_unlinked)
}

/// Executes one synchronous WAA proof generation, mirroring `GatewayStudioRunV1`.
///
/// `input` is the UTF-8 JSON envelope `{ challenge, interpreter, profile, prompt }`.
/// `load_image` performs the credential-free public image probe on behalf of the VM.
/// It must bound its own I/O time: scoped workers join any probe already in flight.
pub fn run_proof(
    input: &[u8],
    load_image: &(dyn Fn(&str) -> bool + Sync),
) -> Result<String, ProofError> {
    run_proof_detailed(input, load_image).map_err(|(kind, _)| kind)
}

pub(crate) fn run_proof_detailed(
    input: &[u8],
    load_image: &(dyn Fn(&str) -> bool + Sync),
) -> Result<String, (ProofError, String)> {
    let request = input::ProofRequest::parse(input).map_err(|err| (ProofError::Failed, err))?;
    if !runtime_linked() {
        return Err((ProofError::Failed, "SpiderMonkey not linked".into()));
    }
    execute_proof(request, load_image)
}

fn execute_proof(
    request: input::ProofRequest,
    load_image: &(dyn Fn(&str) -> bool + Sync),
) -> Result<String, (ProofError, String)> {
    use std::time::{Duration, Instant};

    use sha2::{Digest, Sha256};

    use crate::runtime::{Options, Runtime, VmError};

    const LOCAL_TIMEOUT: Duration = Duration::from_secs(60);

    let deadline = Instant::now() + LOCAL_TIMEOUT;
    let outcome = image_loader::with_pool(deadline, load_image, |images| {
        let runtime = Runtime::new(
            deadline,
            Options {
                challenge: request.challenge,
                interpreter: request.interpreter,
                profile: request.profile,
                image_loader: Some(images),
            },
        )?;
        runtime.fill_prompt(deadline, "Hello", true)?;
        runtime.settle(deadline)?;
        let digest = hex::encode(Sha256::digest(request.prompt.as_bytes()));
        runtime.proof(deadline, &digest, &request.prompt)
    });

    match outcome {
        Ok(proof) if !proof.is_empty() => Ok(proof),
        Ok(_) => Err((ProofError::Failed, "empty proof".into())),
        Err(err @ VmError::TimedOut) => Err((ProofError::TimedOut, err.to_string())),
        Err(err @ VmError::Failed(_)) if Instant::now() >= deadline => {
            Err((ProofError::TimedOut, err.to_string()))
        }
        Err(err @ VmError::Failed(_)) => Err((ProofError::Failed, err.to_string())),
    }
}
