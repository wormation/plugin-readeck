//! Native substitute for the WIT host. The same HTTP cases also run on WASM
//! through plugin_lab.py; this suite additionally checks file transfer imports.
use super::*;
use guest_v3::wormation::node::types::{BatchWindow, PortItems};
use std::{cell::RefCell, collections::VecDeque, process::Command};

thread_local! {
    static STEPS: RefCell<VecDeque<Value>> = const { RefCell::new(VecDeque::new()) };
}

fn next(req: &HttpRequest) -> Value {
    let step = STEPS.with_borrow_mut(|s| s.pop_front().expect("unexpected request"));
    if let Some(url) = step.get("url") {
        assert_eq!(url, &req.url);
    }
    if let Some(method) = step.get("method") {
        assert_eq!(method, &req.method);
    }
    assert!(
        !req.headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    );
    if let Some(headers) = step["expect_headers"].as_object() {
        for (k, v) in headers {
            assert!(
                req.headers
                    .iter()
                    .any(|(key, value)| key == k && value == v)
            );
        }
    }
    let body = req
        .body
        .as_deref()
        .map(|b| serde_json::from_slice::<Value>(b).unwrap());
    assert_eq!(body.as_ref(), step.get("expect_json"));
    step
}

pub fn render(key: &str, origin: &Source) -> Result<String, String> {
    assert_eq!(key, "bookmarkId");
    Ok(json!(format!("b{}", origin.index)).to_string())
}

pub fn http_fetch(req: &HttpRequest) -> Result<HttpResponse, String> {
    let step = next(req);
    if step.get("error").is_some() {
        return Err("lost".into());
    }
    let headers = step["headers"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                .collect()
        })
        .unwrap_or_else(|| vec![("content-type".into(), "application/json".into())]);
    Ok(HttpResponse {
        status: step["status"].as_u64().unwrap_or(200) as u16,
        headers,
        body: step
            .get("json")
            .map(Value::to_string)
            .unwrap_or_else(|| step["body"].as_str().unwrap_or("").into())
            .into_bytes(),
    })
}

pub fn download(req: &HttpRequest) -> Result<String, String> {
    next(req);
    assert_eq!(req.max_response_bytes, 64 * 1024 * 1024);
    Ok(json!({"id":"file","size":12}).to_string())
}

pub fn upload(
    req: &HttpRequest,
    source: &Source,
    id: &str,
    metadata: &str,
) -> Result<HttpResponse, String> {
    let step = next(req);
    let meta: Value = serde_json::from_str(metadata).unwrap();
    assert_eq!(source.index, 0);
    assert_eq!(source.port, "main");
    assert_eq!(id, "input");
    assert_eq!(meta["field"], "data");
    assert_eq!(meta["format"], "form-data");
    assert_eq!(meta["mediaType"], step["mime"]);
    assert!(req.headers.iter().all(|(k, _)| k == "accept"));
    Ok(HttpResponse {
        status: 202,
        headers: vec![],
        body: br#"{"queued":true}"#.to_vec(),
    })
}

fn run(
    kind: &str,
    config: Value,
    items: Value,
    steps: Value,
    keep: bool,
) -> Result<Vec<Outcome>, NodeError> {
    STEPS.set(serde_json::from_value(steps).unwrap());
    let result = Readeck::execute(
        kind.into(),
        Context {
            node_id: "node".into(),
            run_id: "run".into(),
            config: config.to_string(),
            inputs: vec![PortItems {
                port: "main".into(),
                items: items.to_string(),
            }],
            batch: (kind == API).then(|| BatchWindow {
                offset: 0,
                total: items.as_array().unwrap().len() as u32,
            }),
            resumed: false,
            collect_item_errors: keep,
        },
    );
    STEPS.with_borrow(|s| assert!(s.is_empty(), "missing requests: {s:?}"));
    match result? {
        NodeResult::Output(out) => Ok(out),
        _ => panic!("unexpected suspension"),
    }
}

#[test]
fn scripted_api() {
    let fixtures = Command::new("python3")
        .args(["-B", "cases.py"])
        .output()
        .unwrap();
    assert!(fixtures.status.success());
    let cases: Vec<Value> = serde_json::from_slice(&fixtures.stdout).unwrap();
    for mut case in cases {
        let mut config = case["config"].take();
        config["credential"] = case["credential"]["connection"].clone();
        let inputs = case.get("items").cloned().unwrap_or(json!([{}]));
        let out = run(
            API,
            config,
            inputs,
            case["http"].take(),
            case["continue_on_item_errors"] == true,
        );
        let expected = &case["expect"];
        if let Some(error) = expected.get("error") {
            let (kind, message) = match out.unwrap_err() {
                NodeError::Config(m) => ("config", m),
                NodeError::Execution(m) => ("execution", m),
            };
            assert_eq!(error["type"], kind, "{}", case["name"]);
            assert!(message.contains(error["contains"].as_str().unwrap_or("")));
            continue;
        }
        let mut rows = vec![];
        let mut errors = vec![];
        for outcome in out.unwrap() {
            match outcome {
                Outcome::Item(i) => {
                    assert_eq!(i.port, "main");
                    if let Some(origins) = expected.get("origins") {
                        assert_eq!(origins[rows.len()], i.origin.unwrap().index);
                    }
                    rows.push(serde_json::from_str::<Value>(&i.item).unwrap());
                }
                Outcome::Failure(f) => errors.push(f.origin.index),
            }
        }
        assert_eq!(json!(rows), expected["items"], "{}", case["name"]);
        let wanted: Vec<_> = expected["item_errors"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| &e["index"])
            .collect();
        assert_eq!(json!(errors), json!(wanted));
    }
}

fn credential() -> Value {
    json!({"origin":"https://reader.example.org","url":"https://reader.example.org/proxy/api/"})
}

#[test]
fn file_imports() {
    for (op, mime) in [
        ("browser", "text/html"),
        ("csv", "text/csv"),
        ("goodlinks", "application/json"),
        ("pinboard", "application/json"),
        ("linkwarden", "application/json"),
        ("pocket-file", "text/html"),
        ("readwise", "text/csv"),
        ("text", "text/plain"),
    ] {
        let config = json!({"credential":credential(),"resource":"import","operation":op,
                           (format!("confirm_{op}")):op});
        let out = run(FILES, config.clone(), json!([{"binary":{"id":"input","size":5}}]),
            json!([{"method":"POST","mime":mime,"url":format!("https://reader.example.org/proxy/api/bookmarks/import/{op}")}]), false).unwrap();
        assert!(matches!(&out[..], [Outcome::Item(i)] if i.item == r#"{"queued":true}"#));
        assert!(run(FILES, config, json!([{}]), json!([]), false).is_err());
    }
}

#[test]
fn file_exports_and_preflight() {
    for (op, mime) in [("epub", "application/epub+zip"), ("md", "text/markdown")] {
        let config =
            json!({"credential":credential(),"resource":"export","operation":op,"bookmarkId":"b1"});
        let out = run(
            FILES,
            config.clone(),
            json!([{}]),
            json!([{"method":"GET",
            "url":format!("https://reader.example.org/proxy/api/bookmarks/b1/article.{op}"),
            "expect_headers":{"accept":mime}}]),
            false,
        )
        .unwrap();
        let Outcome::Item(ref i) = out[0] else {
            panic!()
        };
        assert_eq!(
            serde_json::from_str::<Value>(&i.item).unwrap()["binary"]["id"],
            "file"
        );
        assert!(run(FILES, config, json!(vec![json!({}); 17]), json!([]), false).is_err());
    }
}

#[test]
fn rejects_mismatched_destination_and_protected_actions() {
    for url in [
        "https://reader.example.org.evil/api",
        "https://reader.example.org/../api",
        "https://reader.example.org/%2e%2e/api",
        "http://reader.example.org/api",
    ] {
        let mut c = credential();
        c["url"] = url.into();
        assert!(
            run(
                API,
                json!({"credential":c,"resource":"instance","operation":"profile"}),
                json!([{}]),
                json!([]),
                false
            )
            .is_err()
        );
    }
    for op in ["token", "device", "revoke", "wallabag"] {
        assert!(
            run(
                API,
                json!({"credential":credential(),"resource":"oauth","operation":op}),
                json!([{}]),
                json!([]),
                false
            )
            .is_err()
        );
    }
}
