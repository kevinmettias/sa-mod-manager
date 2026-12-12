
    fn declared_entry(kind: &str, id: &str) -> serde_json::Value
    {
        return serde_json::json!({
            "id": id,
            "kind": kind,
            "mandatory": true,
        });
    }
