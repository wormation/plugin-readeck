//! Wormation Readeck integration. The host owns authentication and binary data.
use serde_json::{Value, json};
use wormation_plugin_sdk::guest_v3::{
    self, Capability, Context, Descriptor, NodeError, NodeResult, Outcome, OutputItem, Source,
    exports::wormation::node::node::Guest,
    host::{HttpRequest, HttpResponse},
    wormation::node::types::ItemError,
};

mod request;
mod response;

#[cfg(not(test))]
use guest_v3::host;
#[cfg(test)]
#[path = "tests.rs"]
mod host;

const API: &str = "readeck.api";
const FILES: &str = "readeck.files";
const ROUTES: &str = include_str!(concat!(env!("OUT_DIR"), "/routes.json"));

struct Readeck;

impl Guest for Readeck {
    fn descriptors() -> Vec<Descriptor> {
        use Capability::*;
        let node = |kind: &str, name: &str, description: &str, schema: &str, requires| Descriptor {
            kind: kind.into(),
            display_name: name.into(),
            category: "Integrations".into(),
            description: description.into(),
            icon: "plugin:readeck".into(),
            inputs: vec!["main".into()],
            outputs: vec!["main".into()],
            dynamic_outputs: false,
            config_schema: schema.into(),
            automatic_retry: false,
            requires,
        };
        vec![
            node(
                API,
                "Readeck",
                "Save and find bookmarks, read articles, organize highlights, labels and collections, share or sync.",
                include_str!(concat!(env!("OUT_DIR"), "/api.json")),
                vec![Batch, Expressions, Http],
            ),
            node(
                FILES,
                "Readeck Files",
                "Import a bookmarks file or download a saved article as EPUB or Markdown.",
                include_str!(concat!(env!("OUT_DIR"), "/files.json")),
                vec![Expressions, Http, BinaryDownload, BinaryUpload],
            ),
        ]
    }

    fn output_ports(_kind: String, _config: String) -> Vec<String> {
        vec!["main".into()]
    }

    fn execute(kind: String, context: Context) -> Result<NodeResult, NodeError> {
        let config: Value = serde_json::from_str(&context.config)
            .map_err(|_| NodeError::Config("Invalid Readeck settings".into()))?;
        let routes: Value = serde_json::from_str(ROUTES).unwrap();
        let action = request::Action::new(&kind, &config, &routes).map_err(NodeError::Config)?;
        if context
            .batch
            .as_ref()
            .is_some_and(|b| u64::from(b.total) * action.pages > 1024)
        {
            return Err(NodeError::Config(
                "Reduce the number of items or pages to at most 1,024 requests.".into(),
            ));
        }
        let items: Vec<Value> = context
            .inputs
            .iter()
            .find(|i| i.port == "main")
            .map(|i| serde_json::from_str(&i.items))
            .transpose()
            .map_err(|_| NodeError::Execution("Invalid input items".into()))?
            .unwrap_or_default();
        if kind == FILES && items.len() > 16 {
            return Err(NodeError::Config(
                "Run Readeck Files with at most 16 items at once.".into(),
            ));
        }
        let offset = context.batch.as_ref().map_or(0, |batch| batch.offset);
        let mut outcomes = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let origin = Source {
                port: "main".into(),
                index: offset + index as u32,
            };
            match action.run(item, &origin) {
                Ok(rows) => outcomes.extend(rows.into_iter().map(|row| {
                    Outcome::Item(OutputItem {
                        port: "main".into(),
                        item: row.to_string(),
                        origin: Some(origin.clone()),
                    })
                })),
                Err(message) if context.collect_item_errors => {
                    outcomes.push(Outcome::Failure(ItemError { origin, message }));
                }
                Err(message) => return Err(NodeError::Execution(message)),
            }
        }
        Ok(NodeResult::Output(outcomes))
    }
}

guest_v3::export_v3!(Readeck with_types_in guest_v3);
