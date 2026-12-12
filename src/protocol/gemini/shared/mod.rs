mod constants;
mod surface;

pub use constants::{
    GEMINI_API_MODULAR_ADAPTER, GEMINI_API_MODULAR_PROFILE,
    GEMINI_CANVAS_PROGRAM_WEB_REVERSE_MODULAR_ADAPTER,
    GEMINI_CANVAS_PROGRAM_WEB_REVERSE_MODULAR_PROFILE, GEMINI_CANVAS_WEB_REVERSE_MODULAR_ADAPTER,
    GEMINI_CANVAS_WEB_REVERSE_MODULAR_PROFILE, GEMINI_WEB_REVERSE_MODULAR_ADAPTER,
    GEMINI_WEB_REVERSE_MODULAR_PROFILE,
};
pub use surface::{
    modular_surface_descriptors, GeminiSurfaceDescriptor, GeminiSurfaceKind,
    GEMINI_API_MODULAR_SURFACE, GEMINI_CANVAS_PROGRAM_WEB_REVERSE_MODULAR_SURFACE,
    GEMINI_CANVAS_WEB_REVERSE_MODULAR_SURFACE, GEMINI_WEB_REVERSE_MODULAR_SURFACE,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::candidate::ProviderExecutionMode;

    #[test]
    fn modular_canvas_surface_is_browser_owned() {
        assert!(GEMINI_CANVAS_WEB_REVERSE_MODULAR_SURFACE.browser_owned);
        assert_eq!(
            GEMINI_CANVAS_WEB_REVERSE_MODULAR_SURFACE.default_execution_mode,
            ProviderExecutionMode::BrowserBacked
        );
    }

    #[test]
    fn modular_canvas_program_surface_is_browser_owned() {
        assert!(GEMINI_CANVAS_PROGRAM_WEB_REVERSE_MODULAR_SURFACE.browser_owned);
        assert_eq!(
            GEMINI_CANVAS_PROGRAM_WEB_REVERSE_MODULAR_SURFACE.default_execution_mode,
            ProviderExecutionMode::BrowserBacked
        );
    }
}
pub(crate) const GEMINI_WEB_COOKIE_OBJECT_PREFIX: &str = "credential-runtime/gemini-web/";
pub(crate) const CANVAS_HTTP_CHALLENGE_CODE: &str = "gemini_canvas_http_challenge_requires_user";

pub(crate) fn is_browser_challenge(code: Option<&str>) -> bool {
    code == Some(super::web_reverse::GEMINI_WEB_BROWSER_CHALLENGE_REQUIRED_CODE)
        || code == Some(CANVAS_HTTP_CHALLENGE_CODE)
}
