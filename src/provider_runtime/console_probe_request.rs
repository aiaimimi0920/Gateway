//! Backward-compatible single-prompt or bounded test-plan input; never an implicit call.
use crate::error::GatewayError;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ConsoleProbeRequest {
    #[serde(default)]
    pub prompt: String,
    pub model: Option<String>,
    pub credential_ids: Option<Vec<String>>,
    pub test_plan: Option<crate::credential_test_policy::CredentialTestPolicy>,
    pub scope: Option<ConsoleTestScope>,
    pub plan_id: Option<String>,
    pub media: Option<super::media_probe_request::MediaProbeRequest>,
    pub flow_read: Option<crate::upstream::flow_web::FlowRead>,
}

pub(crate) use crate::credential_test_plan::TestScope as ConsoleTestScope;

impl ConsoleProbeRequest {
    pub(crate) const MAX_BODY_BYTES: usize = 256 * 1024;

    pub(crate) fn invalid_input() -> GatewayError {
        GatewayError::bad_request("Invalid manual test: prompt 1..8192 bytes, exact model up to 2048 bytes with a target-specific product limit, and 1..128 unique credential IDs.")
            .with_code("console_probe_input_invalid")
    }

    pub fn parse(body: &[u8]) -> Result<Option<Self>, GatewayError> {
        if body.is_empty() {
            return Ok(None);
        }
        let invalid = Self::invalid_input;
        if body.len() > Self::MAX_BODY_BYTES {
            return Err(invalid());
        }
        let request: Self = serde_json::from_slice(body).map_err(|_| invalid())?;
        if request.flow_read.is_some()
            && (!request.prompt.is_empty()
                || request.media.is_some()
                || request.test_plan.is_some()
                || request.plan_id.is_some()
                || request.scope.is_some()
                || request.model.is_some()
                || request.credential_ids.as_ref().map(Vec::len) != Some(1))
        {
            return Err(invalid());
        }
        if request
            .media
            .as_ref()
            .is_some_and(|media| !media.valid(&request))
        {
            return Err(invalid());
        }
        if (request.test_plan.is_none()
            && request.flow_read.is_none()
            && request.plan_id.is_none()
            && request.prompt.trim().is_empty()
            && !request.media.as_ref().is_some_and(|m| {
                matches!(
                    m.operation,
                    super::media_probe_request::MediaProbeOperation::Layering
                )
            }))
            || request.prompt.len() > 8192
            || request
                .model
                .as_ref()
                .is_some_and(|model| !crate::provider_model_id::valid_structure(model))
            || request.credential_ids.as_ref().is_some_and(|ids| {
                ids.is_empty()
                    || ids.len() > 128
                    || ids.iter().any(|id| id.is_empty() || id.len() > 256)
                    || ids.iter().collect::<std::collections::HashSet<_>>().len() != ids.len()
            })
        {
            return Err(invalid());
        }
        if request.plan_id.as_ref().is_some_and(|id| {
            !crate::credential_test_policy::exact_model(id)
                || request.test_plan.is_some()
                || request.scope.is_some()
                || !request.prompt.is_empty()
                || request.model.is_some()
        }) {
            return Err(invalid());
        }
        if let Some(plan) = &request.test_plan {
            plan.validate_structure().map_err(|message| {
                GatewayError::bad_request(message).with_code("console_probe_input_invalid")
            })?;
            if !request.prompt.is_empty() || request.model.is_some() {
                return Err(invalid());
            }
        }
        if request.scope.as_ref().is_some_and(|scope| match scope {
            ConsoleTestScope::Pool => false,
            ConsoleTestScope::Subpool { id } | ConsoleTestScope::Account { id } => {
                !crate::credential_test_policy::exact_model(id)
            }
        }) || (request.scope.is_some() && request.test_plan.is_none())
        {
            return Err(invalid());
        }
        Ok(Some(request))
    }
}
