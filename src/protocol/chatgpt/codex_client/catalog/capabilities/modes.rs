//! Allow-list only. Never retain account-provided display names or tier descriptions.
use super::*;

// openai/codex@219674a, codex-rs/models-manager/models.json. Apply only after
// validating the origin, transport and exact upstream model in the route index.
pub(crate) const ASTRA: &str = "gpt-6.3-astra";

// Public model support only, not a promise of quota or a ChatGPT account grant.
// https://developers.openai.com/api/docs/guides/ultrafast-mode
pub(crate) const PUBLIC_ULTRAFAST: [&str; 4] =
    ["gpt-6.2-astra", "gpt-6.2-sol", "gpt-6-astra", "gpt-6.1-sol"];

impl Capabilities {
    pub(crate) fn public_speed(model: &str) -> Option<Self> {
        PUBLIC_ULTRAFAST.contains(&model).then(|| Self {
            fast: Some(true),
            ultrafast: Some(true),
            ..Self::default()
        })
    }

    // Public Responses documents five fixed efforts, not Codex's Ultra.
    // https://developers.openai.com/api/docs/models/gpt-6.3-astra
    pub(crate) fn astra_fallback(preset: Option<&str>) -> Self {
        if preset == Some("openai") {
            use Effort::*;
            return Self {
                efforts: Some(vec![Low, Medium, High, Xhigh, Max, Persistent]),
                fast: Some(true),
                ..Self::default()
            };
        }
        Self::default().with_official_defaults(ASTRA)
    }

    pub(crate) fn with_official_defaults(mut self, slug: &str) -> Self {
        if slug == ASTRA {
            self.ultrafast = Option::None;
            use Effort::*;
            if self.efforts.is_none() {
                self.efforts = Some(vec![Low, Medium, High, Xhigh, Max, Ultra, Persistent]);
                self.default_effort.get_or_insert(Low);
            }
            self.fast.get_or_insert(true);
            self.minimal_client_version
                .get_or_insert_with(|| "0.177.0".into());
        }
        self
    }
}

pub(crate) fn version(value: &str) -> Option<[u16; 3]> {
    if value.len() > 17 {
        return None;
    }
    let mut parts = value.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|c| c.is_ascii_digit()) || (part.starts_with('0') && part.len() > 1) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

pub(super) fn tier(entry: &Value, name: &str) -> Option<bool> {
    let contains = |v: &Value, service: bool| {
        v.as_array().is_some_and(|a| {
            a.len() <= 16
                && a.iter().any(|tier| {
                    if service {
                        tier["id"] == name || (name == "fast" && tier["id"] == "priority")
                    } else {
                        tier == name
                    }
                })
        })
    };
    // A present empty, malformed or contradictory declaration wins over a
    // missing key. An unfamiliar tier is never promoted to Fast.
    let speed = entry
        .get("additional_speed_tiers")
        .map(|v| contains(v, false));
    let service = entry.get("service_tiers").map(|v| contains(v, true));
    match (speed, service) {
        (Some(a), Some(b)) => Some(a && b),
        _ => speed.or(service),
    }
}
