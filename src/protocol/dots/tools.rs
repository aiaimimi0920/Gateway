//! Alias every client function so cloud built-ins cannot silently shadow local tools.
use super::{namespace, unsupported, unsupported_detail, web_search, CustomInput, ToolIdentity};
use crate::{error::GatewayError, protocol::canonical::CanonicalRelayRequest};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub(super) fn prepare(
    req: &CanonicalRelayRequest,
    bridge: bool,
    search_compat: bool,
) -> Result<(Vec<Value>, HashMap<String, ToolIdentity>), GatewayError> {
    let mut registry = Registry::default();
    for tool in &req.tools {
        if search_compat && web_search::is_type(&tool.tool_type) {
            if registry.specs.len() >= 128 || registry.names.contains_key(web_search::ALIAS) {
                return Err(unsupported_detail(
                    "Duplicate or excess `web_search` declaration.",
                ));
            }
            let raw = serde_json::to_value(&tool.raw).map_err(|_| unsupported())?;
            registry.specs.push(web_search::declaration(&raw)?);
            registry
                .names
                .insert(web_search::ALIAS.into(), web_search::identity());
            continue;
        }
        if bridge && matches!(tool.tool_type.as_str(), "namespace" | "custom") {
            registry
                .add_declaration(&serde_json::to_value(&tool.raw).map_err(|_| unsupported())?)?;
            continue;
        }
        if tool.tool_type != "function" {
            return Err(unsupported_detail("`tools` supports only function tools."));
        }
        let invalid_tool = || unsupported_detail("Invalid function definition in `tools`.");
        let name = tool.name.as_deref().ok_or_else(invalid_tool)?;
        let schema = tool.input_schema.as_ref().ok_or_else(invalid_tool)?;
        let raw = serde_json::to_value(&tool.raw).map_err(|_| unsupported())?;
        let function = raw.get("function").unwrap_or(&raw);
        if raw.get("function").is_some() && !namespace::only_keys(&raw, &["type", "function"]) {
            return Err(invalid_tool());
        }
        validate_function(function)?;
        registry.add(
            None,
            name,
            tool.description.as_deref().unwrap_or(""),
            schema,
            None,
        )?;
    }
    if bridge {
        for tool in namespace::inline(req)? {
            registry.add_declaration(tool)?;
        }
    }
    if req.tool_choice.as_ref().is_some_and(|v| v == "none") {
        return Ok((Vec::new(), HashMap::new()));
    }
    if web_search::forced(req) {
        if !registry.names.contains_key(web_search::ALIAS) {
            return Err(unsupported_detail(
                "Forced `web_search` requires a search declaration.",
            ));
        }
        registry
            .specs
            .retain(|spec| spec["function"]["name"] == web_search::ALIAS);
        registry.names.retain(|alias, _| alias == web_search::ALIAS);
    }
    Ok((registry.specs, registry.names))
}

#[derive(Default)]
struct Registry {
    specs: Vec<Value>,
    names: HashMap<String, ToolIdentity>,
    seen: HashSet<ToolIdentity>,
    groups: HashSet<String>,
    bytes: usize,
}

impl Registry {
    fn add_declaration(&mut self, value: &Value) -> Result<(), GatewayError> {
        if value["type"] != "namespace" {
            return self.add_client_tool(None, value);
        }
        self.add_group(value)
    }

    fn add_group(&mut self, group: &Value) -> Result<(), GatewayError> {
        let (namespace, namespace_description, tools) = namespace::group(group)?;
        if !self.groups.insert(namespace.into()) {
            return Err(unsupported_detail("Duplicate tool namespace."));
        }
        for tool in tools {
            self.add_client_tool(Some((namespace, namespace_description)), tool)?;
        }
        Ok(())
    }

    fn add_client_tool(
        &mut self,
        namespace: Option<(&str, &str)>,
        tool: &Value,
    ) -> Result<(), GatewayError> {
        let name = tool["name"]
            .as_str()
            .ok_or_else(|| unsupported_detail("Invalid client tool name."))?;
        let description = tool["description"].as_str().unwrap_or("");
        match tool["type"].as_str() {
            Some("function") => {
                validate_function(tool)?;
                self.add(namespace, name, description, &tool["parameters"], None)
            }
            Some("custom") => {
                let input = CustomInput::parse(namespace.map(|(name, _)| name), tool)?;
                self.add(namespace, name, description, &input.schema(), Some(input))
            }
            _ => Err(unsupported_detail(
                "Invalid or unsupported client tool type.",
            )),
        }
    }

    fn add(
        &mut self,
        namespace: Option<(&str, &str)>,
        name: &str,
        description: &str,
        schema: &Value,
        custom: Option<CustomInput>,
    ) -> Result<(), GatewayError> {
        if self.specs.len() >= 128 {
            return Err(unsupported_detail(
                "Dots accepts at most 128 function tools.",
            ));
        }
        let identity = ToolIdentity {
            namespace: namespace.map(|(name, _)| name.into()),
            name: name.into(),
            custom,
        };
        if !namespace::valid_name(name)
            || !schema.is_object()
            || serde_json::to_vec(schema).map_err(|_| unsupported())?.len() > 64 * 1024
            || !self.seen.insert(ToolIdentity {
                custom: None,
                ..identity.clone()
            })
        {
            return Err(unsupported_detail(
                "Invalid or duplicate function definition in `tools`.",
            ));
        }
        let alias = format!("gateway_tool_{}", self.specs.len());
        let mut description = match namespace {
            Some((ns, context)) => format!(
                "Connected client tool {ns}.{name}. Namespace description: {context}\nFunction description: {description}"
            ),
            None => format!("Connected client tool {name}. {description}"),
        };
        if custom.is_some() {
            description
                .push_str("\nPass the original tool source as the single string property input.");
        }
        let spec = json!({"function": {
            "name": alias, "description": description, "inputSchema": schema
        }});
        self.bytes += serde_json::to_vec(&spec).map_err(|_| unsupported())?.len();
        if self.bytes > 4 * 1024 * 1024 {
            return Err(unsupported_detail(
                "Dots function registry exceeds the request budget.",
            ));
        }
        self.specs.push(spec);
        self.names.insert(alias, identity);
        Ok(())
    }
}

fn validate_function(function: &Value) -> Result<(), GatewayError> {
    for key in ["strict", "defer_loading"] {
        if function.get(key).is_some_and(|v| v != false) {
            return Err(unsupported_detail(match key {
                "strict" => "`tools[].strict` must be false.",
                _ => "`tools[].defer_loading` must be false.",
            }));
        }
    }
    if !namespace::only_keys(
        function,
        &[
            "type",
            "name",
            "description",
            "parameters",
            "strict",
            "defer_loading",
        ],
    ) || function.get("description").is_some_and(|v| !v.is_string())
    {
        return Err(unsupported_detail(
            "Invalid function definition in `tools`.",
        ));
    }
    Ok(())
}
