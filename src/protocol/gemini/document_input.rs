//! Preserve the shared Gemini Web/Canvas admission surface and root contract tests.
pub(crate) use gateway_provider_kit::gemini_document::{
    mime_and_extension, openai_file, valid_bytes,
};

#[cfg(test)]
#[path = "document_input/tests.rs"]
mod tests;
