//! Share the credential-free, bounded full image decoder; never fetch URLs.
use crate::{error::GatewayError, protocol::dots};
use std::sync::{Arc, LazyLock};
static ADMISSIONS: LazyLock<Arc<tokio::sync::Semaphore>> =
    LazyLock::new(|| Arc::new(tokio::sync::Semaphore::new(4)));

pub(crate) async fn validate(prepared: &mut dots::request::Prepared) -> Result<(), GatewayError> {
    validate_images(std::mem::take(&mut prepared.images)).await
}

pub(crate) async fn validate_images(images: Vec<(String, Vec<u8>)>) -> Result<(), GatewayError> {
    if images.is_empty() {
        return Ok(());
    }
    let _admission = ADMISSIONS.clone().try_acquire_owned().map_err(|_| {
        dots::stop(
            GatewayError::service_unavailable("Dots image decoding is busy.")
                .with_code("dots_image_decode_busy"),
        )
    })?;
    for (mime, bytes) in images {
        super::public_assets::image::validate(bytes, &mime)
            .await
            .map_err(|_| dots::unsupported())?;
    }
    Ok(())
}
