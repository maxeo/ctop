//! Gli eventi dei container (REQ-20): Docker e Podman parlano la stessa API, ma Podman chiama alcuni eventi
//! in modo diverso (`died` per `die`, `remove` per `destroy`, `health_status` con l'esito tra gli attributi
//! invece che nel nome). Porta di `classifyEvent` di ctop 0.8.19.

use serde_json::Value;

/// Che cosa fare per un evento.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventOp {
    /// Nessun effetto.
    Ignore,
    /// Nuovo esito del controllo di salute.
    Health(String),
    /// Nuovo stato; il container si rilegge anche (per esempio l'uptime dopo `start`).
    Status(String),
    /// Il container si rilegge (`create`, `rename`: `docker compose` rinomina il container provvisorio).
    Refresh,
    /// Il container non c'è più.
    Delete,
}

/// Un evento con l'ID del container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerEvent {
    pub id: String,
    pub op: EventOp,
}

fn status_of(action: &str) -> Option<&'static str> {
    Some(match action {
        "start" | "restart" | "unpause" => "running",
        "die" | "died" | "stop" => "exited",
        "pause" => "paused",
        _ => return None,
    })
}

/// Classifica un evento del motore (una riga JSON del flusso `/events`).
pub fn classify(e: &Value) -> ContainerEvent {
    let get = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    let actor = e.get("Actor");
    let id = match get("id") {
        "" => actor.and_then(|a| a.get("ID")).and_then(Value::as_str).unwrap_or("").to_string(),
        id => id.to_string(),
    };
    let kind = get("Type");
    if !kind.is_empty() && kind != "container" {
        return ContainerEvent { id, op: EventOp::Ignore };
    }
    let action = match get("Action") {
        "" => get("status"),
        a => a,
    };
    let op = if let Some(h) = action.strip_prefix("health_status: ") {
        EventOp::Health(h.to_string())
    } else if action == "health_status" {
        let attr = actor
            .and_then(|a| a.get("Attributes"))
            .and_then(|a| a.get("health_status"))
            .and_then(Value::as_str)
            .unwrap_or("");
        // Podman 4.9 non mette l'esito negli attributi: si rilegge il container
        if attr.is_empty() { EventOp::Refresh } else { EventOp::Health(attr.to_string()) }
    } else if action == "create" || action == "rename" {
        EventOp::Refresh
    } else if action == "destroy" || action == "remove" {
        EventOp::Delete
    } else if let Some(st) = status_of(action) {
        EventOp::Status(st.to_string())
    } else {
        EventOp::Ignore
    };
    ContainerEvent { id, op }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(s: &str) -> EventOp {
        classify(&serde_json::from_str(s).unwrap()).op
    }

    #[test]
    fn req_20_docker_and_podman_event_names() {
        assert_eq!(
            op(r#"{"Type":"container","Action":"health_status: unhealthy","Actor":{"ID":"a"}}"#),
            EventOp::Health("unhealthy".into())
        );
        assert_eq!(
            op(
                r#"{"Type":"container","Action":"health_status","Actor":{"ID":"a","Attributes":{"health_status":"healthy"}}}"#
            ),
            EventOp::Health("healthy".into())
        );
        assert_eq!(op(r#"{"Type":"container","Action":"health_status","Actor":{"ID":"a"}}"#), EventOp::Refresh);
        assert_eq!(op(r#"{"Type":"container","Action":"rename","id":"a"}"#), EventOp::Refresh);
        assert_eq!(op(r#"{"Type":"container","Action":"create","id":"a"}"#), EventOp::Refresh);
        assert_eq!(op(r#"{"Type":"container","Action":"destroy","id":"a"}"#), EventOp::Delete);
        assert_eq!(op(r#"{"Type":"container","Action":"remove","id":"a"}"#), EventOp::Delete);
        assert_eq!(op(r#"{"Type":"container","Action":"died","id":"a"}"#), EventOp::Status("exited".into()));
        assert_eq!(op(r#"{"status":"stop","id":"a"}"#), EventOp::Status("exited".into()));
        assert_eq!(op(r#"{"Type":"container","Action":"exec_start: sh","id":"a"}"#), EventOp::Ignore);
        assert_eq!(op(r#"{"Type":"image","Action":"remove","id":"a"}"#), EventOp::Ignore);
        assert_eq!(
            classify(&serde_json::from_str(r#"{"Type":"container","Action":"start","Actor":{"ID":"x"}}"#).unwrap()).id,
            "x"
        );
    }
}
