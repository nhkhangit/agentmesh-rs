//! JSON-RPC 2.0 Batch Request Dispatcher & Structured Diagnostic Hints.

use serde_json::Value;

pub fn handle_maybe_batch<F>(payload: Value, mut dispatch: F) -> Option<Value>
where
    F: FnMut(Value) -> Option<Value>,
{
    match payload {
        Value::Array(items) => {
            if items.is_empty() {
                return Some(serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32600, "message": "Invalid empty JSON-RPC batch" }
                }));
            }
            let mut responses = Vec::new();
            for item in items {
                if let Some(resp) = dispatch(item) {
                    responses.push(resp);
                }
            }
            if responses.is_empty() {
                None
            } else {
                Some(Value::Array(responses))
            }
        }
        single => dispatch(single),
    }
}
