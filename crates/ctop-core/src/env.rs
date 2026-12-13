//! Istantanea delle variabili d'ambiente: il nucleo non legge mai `std::env`, riceve questa.

use std::collections::BTreeMap;

/// Variabili d'ambiente lette all'avvio (o scritte da un test).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvVars(BTreeMap<String, String>);

impl EnvVars {
    /// Un ambiente vuoto.
    pub fn new() -> Self {
        Self::default()
    }

    /// Imposta una variabile (per i test e per costruire l'istantanea).
    pub fn with(mut self, key: &str, value: &str) -> Self {
        self.0.insert(key.to_string(), value.to_string());
        self
    }

    /// Il valore di una variabile impostata (anche vuota).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// Il valore di una variabile impostata e non vuota.
    pub fn non_empty(&self, key: &str) -> Option<&str> {
        self.get(key).filter(|v| !v.is_empty())
    }

    /// I nomi delle variabili impostate.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

impl<K: Into<String>, V: Into<String>> FromIterator<(K, V)> for EnvVars {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        Self(iter.into_iter().map(|(k, v)| (k.into(), v.into())).collect())
    }
}
