//! Project only searches actually attempted and citations anchored to returned sources.
use super::{Item, Projection};
use crate::{error::GatewayError, protocol::dots::web_search};
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::upstream::dots::search::ResultItem;

pub(super) fn item(id: &str, result: &ResultItem, status: &str, include: bool) -> Value {
    let mut value = json!({"id":id,"type":"web_search_call","status":status});
    if status != "in_progress" {
        value["status"] = json!(if result.sources.is_some() {
            "completed"
        } else {
            "failed"
        });
        value["action"] = json!({"type":"search","query":result.query});
        if include {
            if let Some(sources) = &result.sources {
                value["action"]["sources"] = json!(sources
                    .iter()
                    .map(|s| json!({"type":"url","url":s.url}))
                    .collect::<Vec<_>>());
            }
        }
    } else {
        value["action"] = json!({"type":"search","query":result.query});
    }
    value
}

impl Projection {
    pub(super) fn search(&mut self, result: ResultItem) -> Result<(), GatewayError> {
        let id = format!("ws_dots_{}", uuid::Uuid::new_v4().simple());
        let success = result.sources.is_some();
        self.reserve(
            result.query.len() * 6
                + result.sources.as_ref().map_or(0, |sources| {
                    sources
                        .iter()
                        .map(|s| (s.url.len() + s.title.len()) * 6)
                        .sum()
                }),
        )?;
        let index = self.add_item(Item::Search {
            id: id.clone(),
            result,
            include: self.include_search_sources,
        })?;
        if success {
            self.emit(
                Some("response.web_search_call.completed"),
                json!({"item_id":id,"output_index":index}),
            )?;
        }
        let item = self.output[index].value("completed");
        self.emit(
            Some("response.output_item.done"),
            json!({"output_index":index,"item":item}),
        )
    }

    pub(super) fn attach_citations(&mut self) -> Result<(), GatewayError> {
        let Some(index) = self.message_index else {
            return Ok(());
        };
        let citations = {
            let sources: HashMap<_, _> = self
                .output
                .iter()
                .filter_map(|item| match item {
                    Item::Search { result, .. } => result.sources.as_ref(),
                    _ => None,
                })
                .flatten()
                .map(|source| (source.url.as_str(), source.title.as_str()))
                .collect();
            anchors(self.message_text(), &sources)
        };
        if citations.is_empty() {
            return Ok(());
        }
        let item_id = self.output[index].id().to_owned();
        for (annotation_index, annotation) in citations.iter().enumerate() {
            self.reserve(annotation.to_string().len())?;
            self.emit(Some("response.output_text.annotation.added"), json!({
                "output_index":index,"item_id":item_id,"content_index":0,"annotation_index":annotation_index,
                "annotation":annotation
            }))?;
        }
        let Item::Message { annotations, .. } = &mut self.output[index] else {
            unreachable!()
        };
        *annotations = citations;
        Ok(())
    }
}

pub(super) fn include(req: &crate::protocol::canonical::CanonicalRelayRequest) -> bool {
    req.raw_body["include"]
        .as_array()
        .is_some_and(|items| items.iter().any(|v| v == web_search::INCLUDE))
}

fn anchors(text: &str, sources: &HashMap<&str, &str>) -> Vec<Value> {
    let mut citations = Vec::new();
    if sources.is_empty() {
        return citations;
    }
    let mut byte_offset = 0;
    let mut char_offset = 0;
    for (close, _) in text.match_indices("](") {
        let url_start = close + 2;
        let suffix = &text[url_start..text.floor_char_boundary((url_start + 2049).min(text.len()))];
        let Some(url_end) = suffix.find(')') else {
            continue;
        };
        let url = &suffix[..url_end];
        let Some(title) = sources.get(url) else {
            continue;
        };
        let window = text
            .ceil_char_boundary(close.saturating_sub(256))
            .max(byte_offset);
        if window >= close {
            continue;
        }
        let Some(open) = text[window..close].rfind('[').map(|pos| window + pos) else {
            continue;
        };
        if text[open + 1..close].contains('\n') || open + 1 == close {
            continue;
        }
        let end = url_start + url_end + 1;
        let start_index = char_offset + text[byte_offset..open].chars().count();
        char_offset = start_index + text[open..end].chars().count();
        byte_offset = end;
        citations.push(json!({"type":"url_citation","url":url,"title":title,"start_index":start_index,"end_index":char_offset}));
        if citations.len() >= 24 {
            break;
        }
    }
    citations
}
