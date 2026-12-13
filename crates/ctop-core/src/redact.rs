//! Valori segreti oscurati (REQ-193, REQ-194).

use std::sync::LazyLock;

use regex::Regex;

/// Il testo che sostituisce un valore segreto.
pub const REDACTED: &str = "[REDACTED]";

/// Parti del nome che rendono segreto un valore, senza distinzione tra maiuscole e minuscole (REQ-193).
const SECRET_NAME_PARTS: [&str; 16] = [
    "secret",
    "passwd",
    "password",
    "token",
    "api_key",
    "apikey",
    "access_key",
    "accesskey",
    "private_key",
    "privatekey",
    "credential",
    "auth",
    "dsn",
    "cert",
    "cookie",
    "jwt",
];

/// Credenziali in un indirizzo: `://<utente>:<password>@`.
static CREDENTIALS_IN_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"://[^/@\s]+:[^@\s]+@").expect("espressione valida"));

/// Vero se il nome indica un valore segreto.
pub fn is_secret_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    SECRET_NAME_PARTS.iter().any(|p| lower.contains(p))
}

/// Il valore da mostrare: `[REDACTED]` per un nome segreto o un valore con credenziali in un indirizzo; un
/// valore vuoto resta vuoto (REQ-193).
pub fn redact(name: &str, value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    if is_secret_name(name) || CREDENTIALS_IN_URL.is_match(value) { REDACTED.to_string() } else { value.to_string() }
}

/// Le coppie `(nome, valore)` con i valori oscurati.
pub fn redact_pairs(pairs: &[(String, String)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.clone(), redact(k, v))).collect()
}
