use super::{HttpResponse, Value, json};
use serde_json::Map;

pub fn parse(
    reply: HttpResponse,
    accept: &str,
    op: &str,
    raw: bool,
) -> Result<(Value, Value), String> {
    if !(200..300).contains(&reply.status) {
        let hint = match reply.status {
            401 => "Check the API token.",
            403 => "Check the token permissions.",
            404 => "Check the API base URL and resource ID.",
            409 => "Check for an existing resource.",
            429 => "Rate limited. Check Readeck before trying again.",
            500.. => "Check the instance and any changes before trying again.",
            _ => "Check the selected operation and its fields.",
        };
        return Err(format!("Readeck HTTP {}. {hint}", reply.status));
    }
    let headers: Map<String, Value> = reply
        .headers
        .into_iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), Value::String(v)))
        .filter(|(k, _)| {
            !matches!(
                k.as_str(),
                "authorization" | "cookie" | "set-cookie" | "proxy-authorization"
            )
        })
        .collect();
    let mut body = match accept {
        "text/html" | "text/markdown" | "multipart/mixed" => {
            let text = String::from_utf8(reply.body).map_err(|_| "Expected UTF-8 content.")?;
            if raw {
                Value::String(text)
            } else if accept == "multipart/mixed" {
                let mime = headers
                    .get("content-type")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                multipart(mime, &text)?
            } else if accept == "text/html" {
                json!({"html":text})
            } else {
                json!({"markdown":text})
            }
        }
        _ if reply.body.is_empty() => Value::Null,
        _ => serde_json::from_slice(&reply.body).map_err(
            |_| "Invalid Readeck JSON. Check the API URL and verify any write before retrying.",
        )?,
    };
    if op == "register" {
        let client = body
            .as_object_mut()
            .ok_or("Expected a public client registration.")?;
        client.retain(|name, _| {
            matches!(
                name.as_str(),
                "client_id"
                    | "client_name"
                    | "client_uri"
                    | "logo_uri"
                    | "redirect_uris"
                    | "software_id"
                    | "software_version"
                    | "token_endpoint_auth_method"
                    | "grant_types"
                    | "response_types"
            )
        });
    }
    if op == "save"
        && !raw
        && let Some(id) = headers.get("bookmark-id")
    {
        if body.is_null() {
            body = json!({});
        }
        if let Some(fields) = body.as_object_mut() {
            fields.entry("id").or_insert_with(|| id.clone());
        }
    }
    Ok((json!({"status":reply.status,"headers":headers}), body))
}

pub fn items(mut meta: Value, body: Value, raw: bool) -> Vec<Value> {
    if raw {
        meta["body"] = body;
        return vec![meta];
    }
    let values = match body {
        Value::Array(values) => values,
        Value::Null => return vec![json!({})],
        value => vec![value],
    };
    values
        .into_iter()
        .map(|v| if v.is_object() { v } else { json!({"value":v}) })
        .collect()
}

/// Readeck sync returns a flat, CRLF-delimited MIME stream. Only accept text
/// parts with the documented headers, and require a closing delimiter.
fn multipart(mime: &str, text: &str) -> Result<Value, String> {
    let mut params = mime.split(';');
    if !params
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("multipart/mixed")
    {
        return Err("Expected a multipart/mixed sync response.".into());
    }
    let boundary = params
        .find_map(|param| {
            let (key, value) = param.split_once('=')?;
            key.trim()
                .eq_ignore_ascii_case("boundary")
                .then(|| value.trim().trim_matches('"'))
        })
        .filter(|v| (1..=70).contains(&v.len()) && !v.contains(['\r', '\n']))
        .ok_or("Missing sync boundary.")?;
    let delimiter = format!("--{boundary}");
    let mut rest = text
        .strip_prefix(&delimiter)
        .ok_or("Invalid sync delimiter.")?;
    let next = format!("\r\n{delimiter}");
    let mut parts = Vec::new();
    while !rest.starts_with("--") {
        let (part, tail) = rest
            .strip_prefix("\r\n")
            .and_then(|s| s.split_once(&next))
            .ok_or("Incomplete sync response. Request fewer bookmarks.")?;
        rest = tail;
        let (headers, content) = part
            .split_once("\r\n\r\n")
            .ok_or("Missing sync part headers.")?;
        let field = |key: &str| {
            headers.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case(key).then(|| value.trim())
            })
        };
        let id = field("Bookmark-Id")
            .filter(|s| !s.is_empty())
            .ok_or("Missing sync bookmark ID.")?;
        let kind = field("Type").ok_or("Missing sync part type.")?;
        let data = match kind {
            "json" => serde_json::from_str(content).map_err(|_| "Invalid JSON sync part.")?,
            "html" | "markdown" => Value::String(content.into()),
            _ => return Err("Unsupported sync part. Request text content only.".into()),
        };
        parts.push(json!({"id":id, "type":kind, "filename":field("Filename"), "content":data}));
    }
    if !rest[2..].trim().is_empty() {
        return Err("Invalid end of sync response.".into());
    }
    Ok(Value::Array(parts))
}
