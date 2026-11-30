//! Reserve explicit links before inferring either end of a tool result. Item IDs
//! and correlation IDs are separate namespaces; a result's own ID is not evidence.
use super::{
    is_non_assistant_turn_boundary, nonempty_str, standalone_output_to_message_content, ToolFamily,
};
use crate::error::GatewayError;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};

fn call(item: &Value) -> Option<ToolFamily> {
    ToolFamily::from_call_type(item["type"].as_str()?)
}

fn output(item: &Value) -> Option<ToolFamily> {
    ToolFamily::from_output_type(item["type"].as_str()?)
}

fn invalid(i: usize) -> GatewayError {
    GatewayError::bad_request(format!("Responses input[{i}]: cannot uniquely associate tool output with a compatible preceding call"))
}

// Index both the whole family and each name, so repeated parallel calls or
// unrelated names cannot force a scan of the whole pending history per output.
#[derive(Default)]
struct Pending(HashMap<(ToolFamily, Option<String>), BTreeSet<usize>>);

impl Pending {
    fn update(&mut self, i: usize, item: &Value, insert: bool) {
        let family = call(item).expect("indexed call");
        for name in std::iter::once(None).chain(nonempty_str(item, "name").map(Some)) {
            let set = self.0.entry((family, name.map(str::to_owned))).or_default();
            if insert {
                set.insert(i);
            } else {
                set.remove(&i);
            }
        }
    }

    fn unique(
        &self,
        i: usize,
        family: ToolFamily,
        item: &Value,
    ) -> Result<Option<usize>, GatewayError> {
        let name = nonempty_str(item, "name").map(str::to_owned);
        let mut matches = [
            Some(family),
            (family == ToolFamily::Function).then_some(ToolFamily::LocalShell),
        ]
        .into_iter()
        .flatten()
        .filter_map(|f| self.0.get(&(f, name.clone())))
        .flatten();
        let first = matches.next().copied();
        if matches.next().is_some() {
            Err(invalid(i))
        } else {
            Ok(first)
        }
    }
}

type IdIndex = HashMap<String, Option<usize>>;

fn index(map: &mut IdIndex, id: &str, i: usize) {
    map.entry(id.to_owned())
        .and_modify(|v| *v = None)
        .or_insert(Some(i));
}

fn alias(item: &Value, family: ToolFamily) -> Option<&str> {
    nonempty_str(item, "tool_call_id").or_else(|| {
        (family == ToolFamily::LocalShell)
            .then(|| nonempty_str(item, "call_id"))
            .flatten()
    })
}

struct Calls {
    ids: IdIndex,
    item_ids: IdIndex,
    repaired: HashSet<usize>,
}

fn assign_calls(items: &mut [Value], remote: bool) -> Result<Calls, GatewayError> {
    let mut reserved = HashSet::new();
    let mut known = HashSet::new();
    let mut references = HashSet::new();
    for item in items.iter() {
        let keys: &[&str] = if call(item).is_some() {
            &["call_id", "tool_call_id", "id"]
        } else if let Some(f) = output(item) {
            if let Some(id) = nonempty_str(item, f.output_key()).or_else(|| alias(item, f)) {
                references.insert(id.to_owned());
                reserved.insert(id.to_owned());
            }
            continue;
        } else {
            continue;
        };
        for key in keys {
            if let Some(id) = nonempty_str(item, key) {
                known.insert(id.to_owned());
                reserved.insert(id.to_owned());
            }
        }
    }

    // A stateless client can omit the ID on the call while its output still
    // carries the authoritative ID. Never invent a second ID for that pair.
    let mut inferred = HashMap::new();
    let mut pending = Pending::default();
    if !remote {
        for (i, item) in items.iter().enumerate() {
            if is_non_assistant_turn_boundary(item) {
                pending.0.clear();
            } else if call(item).is_some()
                && nonempty_str(item, "call_id").is_none()
                && nonempty_str(item, "tool_call_id").is_none()
                && !nonempty_str(item, "id").is_some_and(|id| references.contains(id))
            {
                pending.update(i, item, true);
            } else if let Some(f) = output(item) {
                if let Some(id) = nonempty_str(item, f.output_key()).or_else(|| alias(item, f)) {
                    if !known.contains(id) {
                        if let Some(c) = pending.unique(i, f, item)? {
                            inferred.insert(c, id.to_owned());
                            pending.update(c, &items[c], false);
                            known.insert(id.to_owned());
                        }
                    }
                }
            }
        }
    }

    let mut ids = IdIndex::new();
    let mut item_ids = IdIndex::new();
    let mut assigned = HashSet::new();
    for (i, item) in items
        .iter_mut()
        .enumerate()
        .filter(|(_, v)| call(v).is_some())
    {
        if nonempty_str(item, "call_id").is_none() {
            let id = inferred
                .remove(&i)
                .or_else(|| {
                    nonempty_str(item, "tool_call_id")
                        .or_else(|| nonempty_str(item, "id"))
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| {
                    let mut id = format!("call_gw_{i}");
                    for suffix in 1.. {
                        if reserved.insert(id.clone()) {
                            break;
                        }
                        id = format!("call_gw_{i}_{suffix}");
                    }
                    id
                });
            item.as_object_mut()
                .expect("tool item")
                .remove("tool_call_id");
            item["call_id"] = Value::String(id);
            assigned.insert(i);
        }
        index(
            &mut ids,
            item["call_id"].as_str().expect("assigned call ID"),
            i,
        );
        if let Some(id) = nonempty_str(item, "id") {
            index(&mut item_ids, id, i);
        }
    }
    for &i in &assigned {
        if ids[items[i]["call_id"].as_str().unwrap()].is_none() {
            return Err(GatewayError::bad_request(format!(
                "Responses input[{i}]: duplicate repaired call_id"
            )));
        }
    }
    Ok(Calls {
        ids,
        item_ids,
        repaired: assigned,
    })
}

fn set_link(item: &mut Value, family: ToolFamily, id: String) {
    let map = item.as_object_mut().expect("tool output item");
    map.remove("name");
    map.remove("tool_call_id");
    map.insert(family.output_key().into(), Value::String(id));
}

pub(super) fn repair(items: &mut [Value], remote: bool) -> Result<(), GatewayError> {
    let Calls {
        ids,
        item_ids,
        repaired,
    } = assign_calls(items, remote)?;
    // Value is true only for a repaired output: clean links are never rewritten.
    let mut claimed = HashMap::new();
    let mut start = 0;
    for i in 0..items.len() {
        let item = &items[i];
        if is_non_assistant_turn_boundary(item) {
            start = i + 1;
        }
        let Some(f) = output(item) else { continue };
        let compatible = |c: usize| {
            (start..i).contains(&c)
                && call(&items[c]).unwrap().matches_output(f)
                && nonempty_str(item, "name")
                    .is_none_or(|n| nonempty_str(&items[c], "name") == Some(n))
        };
        if let Some(id) = nonempty_str(item, f.output_key()) {
            let previous = claimed.insert(id.to_owned(), false);
            if previous == Some(true)
                || ids.get(id).copied().flatten().is_some_and(|c| {
                    repaired.contains(&c) && (previous.is_some() || !compatible(c))
                })
            {
                return Err(invalid(i));
            }
            continue;
        }
        let Some(key) = alias(item, f) else { continue };
        let id = match ids.get(key).or_else(|| item_ids.get(key)) {
            Some(Some(c))
                if compatible(*c) && ids[items[*c]["call_id"].as_str().unwrap()].is_some() =>
            {
                items[*c]["call_id"].as_str().unwrap()
            }
            None if remote => key,
            _ => return Err(invalid(i)),
        }
        .to_owned();
        if claimed.insert(id.clone(), true).is_some() {
            return Err(invalid(i));
        }
        set_link(&mut items[i], f, id);
    }

    let mut pending = Pending::default();
    for i in 0..items.len() {
        let item = &items[i];
        if is_non_assistant_turn_boundary(item) {
            pending.0.clear();
        } else if call(item).is_some() && !claimed.contains_key(item["call_id"].as_str().unwrap()) {
            pending.update(i, item, true);
        } else if let Some(f) = output(item) {
            if nonempty_str(item, f.output_key()).is_some() {
                continue;
            }
            if let Some(c) = pending.unique(i, f, item)? {
                let id = items[c]["call_id"].as_str().unwrap();
                if ids[id].is_none() {
                    return Err(invalid(i));
                }
                pending.update(c, &items[c], false);
                let id = id.to_owned();
                set_link(&mut items[i], f, id);
            } else if matches!(f, ToolFamily::Function | ToolFamily::Custom) {
                items[i] = json!({"type":"message","role":"user","content":standalone_output_to_message_content(item)});
            } else {
                // A screenshot or shell result is not standalone user-authored context.
                return Err(invalid(i));
            }
        }
    }
    Ok(())
}
