use serde_json::{Map, Value, json};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct EventHub {
    tx: broadcast::Sender<String>,
}

impl EventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.tx.subscribe()
    }

    pub fn emit(&self, event_type: &str, repository_id: i64, mut payload: Map<String, Value>) {
        payload.insert("type".to_string(), Value::String(event_type.to_string()));
        payload.insert("repository_id".to_string(), json!(repository_id));
        payload.insert("ts".to_string(), json!(now_ms()));
        let _ = self.tx.send(Value::Object(payload).to_string());
    }
}

pub fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}
