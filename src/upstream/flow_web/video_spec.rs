//! Exact HTrJv video metadata. Unknown layouts stay in the raw catalog, never
//! turn into a nearest-duration or default-resolution quote.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Text,
    FirstFrame,
    FirstLastFrame,
    Reference,
    Extend,
    Edit,
    Upscale,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Orientation {
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct VideoSpec {
    mode: Mode,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_seconds: Option<u8>,
    resolution: String,
    orientations: Vec<Orientation>,
}

// Each alternative declares a complete set of input roles. Don't classify
// reference editing or extension as reference generation by matching a prefix.
fn mode(roles: &Value) -> Option<Mode> {
    if roles == &json!([[[[1, 6]], [[1, 6, 18, 19]], [[1, 6, 18]]]]) {
        return Some(Mode::Reference);
    }
    let [[[inputs]]] = <[[[Vec<u8>; 1]; 1]; 1]>::deserialize(roles).ok()?;
    Some(match inputs.as_slice() {
        [1] => Mode::Text,
        [1, 5] => Mode::FirstFrame,
        [1, 5, 7] => Mode::FirstLastFrame,
        [1, 14] | [1, 14, 6, 18, 19] => Mode::Extend,
        [1, 6, 18, 19, 20] => Mode::Edit,
        [15 | 16 | 21] => Mode::Upscale,
        _ => return None,
    })
}

impl VideoSpec {
    pub(super) fn parse(entry: &Value, id: &str) -> Option<Self> {
        let mode = mode(entry.get(7)?)?;
        let [aspects] = <[Vec<u8>; 1]>::deserialize(entry.get(12)?).ok()?;
        let orientations = match aspects.as_slice() {
            [2, 1] | [1, 2] => vec![Orientation::Landscape, Orientation::Portrait],
            [2] => vec![Orientation::Landscape],
            [1] => vec![Orientation::Portrait],
            _ => return None,
        };
        let target = match entry.get(23)?.as_array()?.as_slice() {
            [target] => target,
            [target, flag] if mode == Mode::Extend && flag == &json!([true]) => target,
            _ => return None,
        };
        let [code] = <[u8; 1]>::deserialize(target).ok()?;
        let resolution = match code {
            4 => "360p",
            1 => "720p",
            2 => "1080p",
            3 => "4K",
            _ => return None,
        };
        let duration_seconds = match mode {
            // These are transformations: the upsampler's 60 is NOT a requested duration.
            Mode::Edit | Mode::Upscale => None,
            _ => {
                let seconds = u8::try_from(entry.get(16)?.as_u64()?).ok()?;
                if !(3..=15).contains(&seconds) {
                    return None;
                }
                for part in id.split('_') {
                    if let Some(n) = part.strip_suffix('s').and_then(|n| n.parse::<u32>().ok()) {
                        if n != u32::from(seconds) {
                            return None;
                        }
                    }
                }
                Some(seconds)
            }
        };
        Some(Self {
            mode,
            duration_seconds,
            resolution: resolution.into(),
            orientations,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upstream::flow_web::catalog;

    fn entry() -> Value {
        let mut row = json!(vec![Value::Null; 24]);
        row[0] = json!("fixture_6s");
        row[4] = json!([[2, [[null, 0]]]]);
        row[7] = json!([[[[1, 5, 7]]]]);
        row[12] = json!([[2, 1]]);
        row[16] = json!(6);
        row[23] = json!([[4]]);
        row
    }

    #[test]
    fn flow_web_exact_video_spec_keeps_tier_price_and_excludes_images() {
        let family = json!([["Demo", [entry()], true]]);
        let data = json!([[null, null, null, null, family, family]]);
        let output = serde_json::to_value(catalog::parse(&data, &json!([7, 2])).unwrap()).unwrap();
        let families = &output["families"];
        assert_eq!(
            families[0]["variants"][0],
            json!({"id":"fixture_6s", "credits":0})
        );
        assert_eq!(
            families[1]["variants"][0],
            json!({
                "id":"fixture_6s","credits":0,
                "videoSpec":{"mode":"first_last_frame","durationSeconds":6,"resolution":"360p",
                             "orientations":["landscape","portrait"]}
            })
        );
    }

    #[test]
    fn flow_web_video_roles_transformations_and_unknown_fields() {
        for (roles, expected) in [
            (json!([[[[1]]]]), Mode::Text),
            (json!([[[[1, 5]]]]), Mode::FirstFrame),
            (
                json!([[[[1, 6]], [[1, 6, 18, 19]], [[1, 6, 18]]]]),
                Mode::Reference,
            ),
            (json!([[[[1, 14, 6, 18, 19]]]]), Mode::Extend),
            (json!([[[[1, 6, 18, 19, 20]]]]), Mode::Edit),
            (json!([[[[16]]]]), Mode::Upscale),
        ] {
            let mut row = entry();
            row[7] = roles;
            row[12] = json!([[1]]);
            if expected == Mode::Extend {
                row[23] = json!([[1], [true]]);
            }
            if expected == Mode::Upscale {
                row[16] = json!(60);
                row[23] = json!([[3]]);
            }
            let spec = VideoSpec::parse(&row, "fixture").unwrap();
            assert_eq!(spec.mode, expected);
            assert_eq!(
                spec.duration_seconds.is_none(),
                matches!(expected, Mode::Edit | Mode::Upscale)
            );
            assert_eq!(
                serde_json::to_value(spec).unwrap()["orientations"],
                json!(["portrait"])
            );
        }
        for (i, invalid) in [
            (7, json!([[[[1, 5, 8]]]])),
            (12, json!([[2, 2]])),
            (16, json!(5)),
            (16, json!(null)),
            (23, json!([[0]])),
            (23, json!([[1], [true]])),
        ] {
            let mut row = entry();
            row[i] = invalid;
            assert!(VideoSpec::parse(&row, "fixture_6s").is_none());
        }
    }
}
