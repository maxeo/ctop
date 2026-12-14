//! Suggerimenti per una parola scritta male (REQ-228), come fa git: `did you mean --install?` sotto l'errore.
//! Il programma suggerisce soltanto e non esegue mai la parola corretta al posto di quella scritta.

use crate::i18n::{Lang, Text, tr};

/// La riga `did you mean <prefisso><parola>?` per le parole vicine a `input`, più parole unite da ` or ` e
/// quelle con spazi tra virgolette; `None` se nessuna è vicina.
pub fn did_you_mean(lang: Lang, input: &str, candidates: &[&str], prefix: &str) -> Option<String> {
    let words = similar(input, candidates);
    if words.is_empty() {
        return None;
    }
    // una parola con spazi (`mem %`) tra virgolette, come va scritta nel terminale
    let quote = |w: &str| if w.contains(' ') { format!("\"{w}\"") } else { w.to_string() };
    let list: Vec<String> = words.iter().map(|w| format!("{prefix}{}", quote(w))).collect();
    let list = list.join(&tr(lang, Text::DidYouMeanOr, &[]));
    Some(tr(lang, Text::DidYouMean, &[("list", &list)]))
}

/// Le modifiche per passare da `a` a `b`: una lettera aggiunta, tolta, cambiata o due vicine scambiate
/// contano 1 (distanza di Damerau-Levenshtein ristretta, la stessa di git).
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[a.len()][b.len()]
}

/// Le parole di `candidates` vicine a `input`, senza distinguere maiuscole e minuscole: al massimo 2 modifiche
/// e meno di metà delle lettere della parola suggerita (così `-x` non diventa `-a` e `nope` non diventa
/// `name`). Restano quelle alla distanza più piccola, in ordine alfabetico; vuoto se nessuna è vicina o se
/// `input` è già una di loro.
pub fn similar<'a>(input: &str, candidates: &[&'a str]) -> Vec<&'a str> {
    if candidates.contains(&input) {
        return Vec::new();
    }
    let lower = input.to_lowercase();
    let mut found: Vec<(usize, &str)> = candidates
        .iter()
        .map(|c| (edit_distance(&lower, &c.to_lowercase()), *c))
        .filter(|(d, c)| *d <= 2 && 2 * d < c.chars().count())
        .collect();
    let Some(best) = found.iter().map(|(d, _)| *d).min() else {
        return Vec::new();
    };
    found.retain(|(d, _)| *d == best);
    let mut words: Vec<&str> = found.into_iter().map(|(_, c)| c).collect();
    words.sort_unstable();
    words
}
