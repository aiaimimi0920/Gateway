//! Rust port of upstream `AIStudio2API/internal/waa` (MIT, pinned revision
//! `9b694a6b7c6439db1767a577994dfcc87a3cf588`) and `GatewayStudioRunV1`.
//!
//! Runs BotGuard's WAA interpreter inside an embedded Firefox 152 SpiderMonkey
//! context on a dedicated OS thread. SpiderMonkey is linked only when the
//! prebuilt MSVC archives from `spidermonkey.lock.json` are present; otherwise
//! `runtime_linked()` reports `false` and `run_proof` fails cleanly.

mod event_loop;
mod ffi;
mod host;
mod input;
mod mozjs;
mod runtime;
mod web_helpers;

#[cfg(test)]
mod tests;

pub use input::interpreter_hash;
pub use mozjs::mzGoNative;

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
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use sha2::{Digest, Sha256};

    use crate::host::ImageLoadRequest;
    use crate::runtime::{Options, Runtime, VmError};

    const LOCAL_TIMEOUT: Duration = Duration::from_secs(60);
    const MAX_IMAGE_URL_LEN: usize = 16384;

    let deadline = Instant::now() + LOCAL_TIMEOUT;
    let outcome = std::thread::scope(|scope| -> Result<String, VmError> {
        let (img_tx, img_rx) = mpsc::channel::<ImageLoadRequest>();
        scope.spawn(move || {
            while let Ok(job) = img_rx.recv() {
                scope.spawn(move || {
                    let allowed = !job.address.is_empty()
                        && job.address.len() <= MAX_IMAGE_URL_LEN
                        && Instant::now() < deadline;
                    let loaded = allowed && load_image(&job.address);
                    (job.finish)(loaded);
                });
            }
        });

        let runtime = Runtime::new(
            deadline,
            Options {
                challenge: request.challenge,
                interpreter: request.interpreter,
                profile: request.profile,
                image_loader: Some(img_tx),
            },
        )?;
        let step = (|| -> Result<String, VmError> {
            runtime.fill_prompt(deadline, "Hello", true)?;
            runtime.settle(deadline)?;
            let digest = hex::encode(Sha256::digest(request.prompt.as_bytes()));
            runtime.proof(deadline, &digest, &request.prompt)
        })();
        // Close the VM before exiting `thread::scope` so `img_tx` drops and the
        // scoped image dispatcher terminates cleanly.
        runtime.close();
        step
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
