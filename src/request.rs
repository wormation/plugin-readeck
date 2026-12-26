use super::{FILES, HttpRequest, Source, Value, host, json, response};
use serde_json::Map;
use std::fmt::Write;

pub struct Action<'a> {
    base: &'a str,
    config: &'a Value,
    route: &'a Value,
    op: &'a str,
    raw: bool,
    pub pages: u64,
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            write!(out, "%{b:02X}").unwrap();
        }
    }
    out
}

fn base_url(credential: &Value) -> Result<&str, String> {
    let url = credential["url"]
        .as_str()
        .unwrap_or("")
        .trim_end_matches('/');
    let origin = credential["origin"]
        .as_str()
        .unwrap_or("")
        .trim_end_matches('/');
    if !origin.starts_with("https://")
        || origin.len() <= 8
        || !origin[8..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.:[]".contains(&b))
        || !url
            .strip_prefix(origin)
            .is_some_and(|path| path.starts_with('/') && path.ends_with("/api"))
        || url[origin.len() + 1..].split('/').any(|s| {
            matches!(s, "" | "." | "..")
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        })
    {
        return Err(
            "Select a Readeck credential with an HTTPS API base URL ending in /api.".into(),
        );
    }
    Ok(url)
}

fn array(input: Value) -> Option<Vec<Value>> {
    match input {
        Value::Array(values) => Some(values),
        Value::String(s) if s.trim_start().starts_with('[') => serde_json::from_str(&s).ok(),
        Value::String(s) => Some(s.split(',').map(|s| json!(s.trim())).collect()),
        _ => None,
    }
}

fn normalize(name: &str, rule: &Value, value: Value) -> Result<Option<Value>, String> {
    let required = rule["required"] == true;
    let kind = rule["type"].as_str().unwrap();
    let missing = value.is_null()
        || value.as_str().is_some_and(|s| s.trim().is_empty())
        || (value == "omit"
            && (kind == "boolean" || (kind == "string" && rule["enum"].is_array())));
    if missing {
        return if required {
            Err(format!("Provide {name}."))
        } else {
            Ok(None)
        };
    }
    let invalid = || format!("Check {name}: invalid value for this Readeck operation.");
    let valid_choice = |v: &Value| rule["enum"].as_array().is_none_or(|a| a.contains(v));
    let result = match kind {
        "integer" => {
            let n = value
                .as_u64()
                .or_else(|| value.as_str()?.parse().ok())
                .ok_or_else(invalid)?;
            if n < rule["minimum"].as_u64().unwrap_or(0)
                || n > rule["maximum"].as_u64().unwrap_or(i32::MAX as u64)
            {
                return Err(invalid());
            }
            json!(n)
        }
        "boolean" => match value {
            Value::Bool(_) => value,
            _ if value == "true" => Value::Bool(true),
            _ if value == "false" => Value::Bool(false),
            _ => return Err(invalid()),
        },
        "array" => {
            let values = array(value).ok_or_else(invalid)?;
            if (required && values.is_empty())
                || values
                    .iter()
                    .any(|v| !valid_choice(v) || v.as_str().is_none_or(|s| s.trim().is_empty()))
            {
                return Err(invalid());
            }
            Value::Array(values)
        }
        _ => {
            let text = value.as_str().ok_or_else(invalid)?;
            if rule["nullable"] == true && text == "null" {
                return Ok(Some(Value::Null));
            }
            if !valid_choice(&value)
                || rule["maxLength"]
                    .as_u64()
                    .is_some_and(|n| text.chars().count() > n as usize)
                || (name == "client_uri" && !text.starts_with("https://"))
                || (name == "url" && !text.starts_with("https://") && !text.starts_with("http://"))
                || (name == "email"
                    && !text
                        .split_once('@')
                        .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()))
                || (name == "logo_uri" && !text.starts_with("data:image/png;base64,"))
            {
                return Err(invalid());
            }
            if rule["token"].is_string()
                && name != "labelName"
                && (!text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                    || matches!(
                        text,
                        "sync" | "annotations" | "collections" | "labels" | "import"
                    ))
            {
                return Err(invalid());
            }
            value
        }
    };
    Ok(Some(result))
}

impl<'a> Action<'a> {
    pub fn new(kind: &str, config: &'a Value, routes: &'a Value) -> Result<Self, String> {
        let op = config["operation"]
            .as_str()
            .ok_or("Choose a Readeck operation.")?;
        let route = &routes[op];
        if route["kind"] != kind || route["resource"] != config["resource"] {
            return Err("Choose an operation for the selected Readeck resource.".into());
        }
        if let Some(key) = route["confirm"].as_str()
            && config[key] != op
        {
            return Err("Confirm the selected Readeck action before running.".into());
        }
        if let Some(key) = route["deletion"].as_str()
            && (config[key] == "true" || config[key] == true)
            && config[format!("schedule_{op}")] != op
        {
            return Err("Confirm scheduled deletion before running.".into());
        }
        if op == "list"
            && config.get("filters").is_some()
            && !matches!(config["filters"].as_str(), Some("common" | "all"))
        {
            return Err("Choose Common or All filters.".into());
        }
        let raw = match config.get("useRawData") {
            _ if route["resource"] == "export" => false,
            Some(Value::Bool(b)) => *b,
            None => false,
            _ => return Err("Raw data must be a boolean.".into()),
        };
        let pages = if route["params"].get("limit").is_some() && config.get("pages").is_some() {
            config["pages"]
                .as_u64()
                .filter(|n| (1..=10).contains(n))
                .ok_or("Choose between 1 and 10 pages.")?
        } else {
            1
        };
        Ok(Self {
            base: base_url(&config["credential"])?,
            config,
            route,
            op,
            raw,
            pages,
        })
    }

    fn prepare(&self, origin: &Source) -> Result<Request<'_>, String> {
        let method = self.route["method"].as_str().unwrap();
        let mut path = self.route["path"]
            .as_str()
            .unwrap()
            .replace("{format}", if self.op == "epub" { "epub" } else { "md" });
        let mut data = Map::new();
        let mut accept = match self.op {
            "article" => "text/html",
            "markdown" | "md" => "text/markdown",
            "epub" => "application/epub+zip",
            "sync" => "multipart/mixed",
            _ => "application/json",
        };
        for (name, rule) in self.route["params"].as_object().unwrap() {
            if rule["advanced"] == true && self.config["filters"] != "all" {
                continue;
            }
            let input = self.config.get(name).unwrap_or(&rule["default"]);
            let value = if input.as_str().is_some_and(|s| s.contains("{{")) {
                if rule["type"] == "boolean"
                    || (rule["type"] == "string" && rule["enum"].is_array())
                {
                    return Err(format!("Choose a literal value for {name}."));
                }
                let text = host::render(name, origin)
                    .map_err(|_| format!("Could not evaluate {name}."))?;
                serde_json::from_str(&text)
                    .map_err(|_| format!("Invalid expression result for {name}."))?
            } else {
                input.clone()
            };
            let Some(v) = normalize(name, rule, value)? else {
                continue;
            };
            if let Some(token) = rule["token"].as_str() {
                path = path.replace(token, &encode(v.as_str().unwrap()));
            } else if name == "accept" {
                if v == "html" {
                    accept = "text/html";
                }
            } else {
                data.insert(rule["wire"].as_str().unwrap().into(), v);
            }
        }
        if method == "PATCH" && data.is_empty() {
            return Err("Choose at least one property to change.".into());
        }
        if self.op == "sync"
            && !["with_json", "with_html", "with_markdown"]
                .iter()
                .any(|k| data.get(*k) == Some(&Value::Bool(true)))
        {
            return Err("Include JSON, HTML or Markdown when fetching content.".into());
        }
        if self.op == "register"
            && data
                .get("grant_types")
                .and_then(Value::as_array)
                .is_none_or(|grants| grants.iter().any(|v| v == "authorization_code"))
            && data
                .get("redirect_uris")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
        {
            return Err("Add a redirect URI for the authorization code grant.".into());
        }
        Ok(Request {
            method,
            url: format!("{}{path}", self.base),
            data,
            accept,
        })
    }

    pub fn run(&self, item: &Value, origin: &Source) -> Result<Vec<Value>, String> {
        let mut request = self.prepare(origin)?;
        if self.route["kind"] == FILES {
            return self.transfer(&request, item, origin);
        }
        let mut first_headers = None;
        let mut combined = Vec::new();
        let mut bytes = 0;
        for _ in 0..self.pages {
            let reply = host::http_fetch(&request.http()).map_err(|_| {
                if request.method == "GET" && self.op != "link" {
                    "Readeck request failed. Check the connection, grants and response size."
                } else {
                    "Readeck outcome unknown. Check the instance before repeating this action."
                }
            })?;
            bytes += reply.body.len();
            if bytes > 8 * 1024 * 1024 {
                return Err("Pages exceed 8 MiB. Reduce the page size or page count.".into());
            }
            let (meta, data) = response::parse(reply, request.accept, self.op, self.raw)?;
            if self.pages == 1 {
                return Ok(response::items(meta, data, self.raw));
            }
            let Value::Array(rows) = data else {
                return Err("Expected a Readeck list.".into());
            };
            let count = rows.len() as u64;
            let offset = request.data["offset"].as_u64().unwrap() + count;
            let total = meta["headers"]["total-count"]
                .as_str()
                .and_then(|v| v.parse::<u64>().ok());
            first_headers.get_or_insert(meta);
            combined.extend(rows);
            if count == 0
                || total.map_or(count < request.data["limit"].as_u64().unwrap(), |n| {
                    offset >= n
                })
            {
                break;
            }
            request.data.insert("offset".into(), json!(offset));
        }
        Ok(response::items(
            first_headers.unwrap(),
            Value::Array(combined),
            self.raw,
        ))
    }

    fn transfer(
        &self,
        request: &Request<'_>,
        item: &Value,
        origin: &Source,
    ) -> Result<Vec<Value>, String> {
        let mut http = request.http();
        if let Some(upload) = self.route.get("upload") {
            let binary = &item["binary"];
            let id = binary["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Supply an input file with binary.id.")?;
            if binary["size"].as_u64().is_some_and(|n| n > 5_000_000) {
                return Err("The import file exceeds 5,000,000 bytes.".into());
            }
            http.max_response_bytes = 65536;
            let reply = host::upload(&http, origin, id, &upload.to_string()).map_err(
                |_| "Import outcome unknown. Check Readeck before repeating the import.",
            )?;
            let (meta, data) = response::parse(reply, request.accept, self.op, self.raw)?;
            Ok(response::items(meta, data, self.raw))
        } else {
            http.max_response_bytes = 64 * 1024 * 1024;
            let text = host::download(&http).map_err(
                |_| "Article download failed. Check the bookmark, size and download grant.",
            )?;
            let binary: Value =
                serde_json::from_str(&text).map_err(|_| "Invalid download reference.")?;
            if !binary["id"].is_string() {
                return Err("Missing download reference.".into());
            }
            Ok(vec![
                json!({"binary":binary, "format":self.op, "mediaType":request.accept}),
            ])
        }
    }
}

struct Request<'a> {
    method: &'a str,
    url: String,
    data: Map<String, Value>,
    accept: &'static str,
}

impl Request<'_> {
    fn http(&self) -> HttpRequest {
        let mut url = self.url.clone();
        let mut headers = vec![("accept".into(), self.accept.into())];
        let mut body = None;
        if self.method == "GET" {
            let mut query = Vec::new();
            for (key, value) in &self.data {
                let values = value
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(std::slice::from_ref(value));
                for v in values {
                    let text = v
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_string());
                    query.push(format!("{key}={}", encode(&text)));
                }
            }
            if !query.is_empty() {
                url.push('?');
                url.push_str(&query.join("&"));
            }
        } else if !self.data.is_empty() {
            headers.push(("content-type".into(), "application/json".into()));
            body = Some(serde_json::to_vec(&self.data).unwrap());
        }
        HttpRequest {
            method: self.method.into(),
            url,
            headers,
            body,
            max_response_bytes: 2 * 1024 * 1024,
            timeout_ms: 20_000,
        }
    }
}
