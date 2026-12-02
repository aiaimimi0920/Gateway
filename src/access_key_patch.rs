//! Sparse operator edits. The storage owner merges groups under the key row lock.
use crate::{
    access_balance::quota::KeyQuotaInput, access_key_groups::group_ids, error::GatewayError,
    routing::config::RouteConfigSnapshot,
};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccessKeyPatch {
    groups: Option<GroupEdit>,
    #[serde(default, deserialize_with = "present_expiry")]
    pub expires_at: Option<Option<String>>,
    pub quota: Option<KeyQuotaInput>,
}

fn present_expiry<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupEdit {
    mode: GroupMode,
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum GroupMode {
    Replace,
    Append,
}

pub fn parse_expiry(value: &str) -> Result<OffsetDateTime, GatewayError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| GatewayError::bad_request("expiresAt must be an RFC3339 timestamp"))
}

impl AccessKeyPatch {
    pub fn validate(&self, snapshot: &RouteConfigSnapshot) -> Result<(), GatewayError> {
        if self.groups.is_none() && self.expires_at.is_none() && self.quota.is_none() {
            return Err(GatewayError::bad_request("Empty access key patch"));
        }
        if let Some(Some(value)) = &self.expires_at {
            parse_expiry(value)?;
        }
        if let Some(quota) = &self.quota {
            quota.validate()?;
        }
        if let Some(edit) = &self.groups {
            group_ids(Some(&json!({"accountGroupIds":edit.ids})))?;
            for id in &edit.ids {
                snapshot.account_group_constraint(Some(id)).map_err(|_| {
                    GatewayError::bad_request(format!(
                        "Entitlement group '{id}' is missing or disabled"
                    ))
                    .with_code("access_key_group_unavailable")
                })?;
            }
        }
        Ok(())
    }

    pub fn apply(
        &self,
        status: &str,
        kind: &str,
        metadata: &mut Option<Value>,
    ) -> Result<(), GatewayError> {
        if status == "revoked" {
            return Err(GatewayError::conflict("Cannot edit a revoked access key"));
        }
        if (self.groups.is_some()
            || self
                .quota
                .as_ref()
                .is_some_and(|q| q.mode == "cash_prepaid"))
            && !matches!(kind, "normal" | "user")
        {
            return Err(GatewayError::bad_request(
                "Key edit requires a normal access key",
            ));
        }
        let Some(edit) = &self.groups else {
            return Ok(());
        };
        let mut ids = match edit.mode {
            GroupMode::Replace => Vec::new(),
            GroupMode::Append => group_ids(metadata.as_ref())?.unwrap_or_default(),
        };
        for id in &edit.ids {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        if ids.len() > 128 {
            return Err(GatewayError::bad_request(
                "Too many entitlement groups after append",
            ));
        }
        let map = metadata
            .get_or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| GatewayError::bad_request("Access key metadata must be an object"))?;
        map.insert("accountGroupIds".into(), json!(ids));
        Ok(())
    }
}
