//! REQ-203: ogni requisito da REQ-1 a REQ-228 ha almeno un test con il suo numero nel nome (`req_<n>_...`,
//! anche più numeri di seguito: `req_3_req_5_...`) in uno dei crate, oppure una voce nella prima colonna di
//! `docs/spec/verifica-manuale.md` (`REQ-n`, `REQ-a, REQ-b` o l'intervallo `REQ-a - REQ-b`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Il numero più alto dei requisiti dell'SRS.
const LAST_REQ: u32 = 228;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "target" && n != "registrate") {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// I numeri dei requisiti nei nomi delle funzioni di test `fn req_<n>[_req_<m>...]_...`.
fn numbers_in_test_names(source: &str) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for (i, _) in source.match_indices("fn req_") {
        let name: String = source[i + 3..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let parts: Vec<&str> = name.split('_').collect();
        let mut k = 0;
        while k + 1 < parts.len() && parts[k] == "req" {
            match parts[k + 1].parse::<u32>() {
                Ok(n) => out.insert(n),
                Err(_) => break,
            };
            k += 2;
        }
    }
    out
}

/// I numeri nella prima colonna dell'elenco manuale.
fn numbers_in_manual_list(text: &str) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for line in text.lines().filter(|l| l.starts_with("| REQ-")) {
        let cell = line.split('|').nth(1).unwrap_or("");
        let nums: Vec<(usize, u32)> = cell
            .match_indices("REQ-")
            .filter_map(|(i, _)| {
                let d: String = cell[i + 4..].chars().take_while(char::is_ascii_digit).collect();
                d.parse().ok().map(|n| (i, n))
            })
            .collect();
        for (j, &(i, n)) in nums.iter().enumerate() {
            out.insert(n);
            // "REQ-a - REQ-b": intervallo
            if let Some(&(i2, m)) = nums.get(j + 1) {
                let between = &cell[i..i2];
                if between.contains(" - ") {
                    out.extend(n..=m);
                }
            }
        }
    }
    out
}

#[test]
fn req_203_every_requirement_has_a_test_or_a_manual_check() {
    let mut files = Vec::new();
    rust_files(&root().join("crates"), &mut files);
    let mut tested = BTreeSet::new();
    for f in &files {
        tested.extend(numbers_in_test_names(&std::fs::read_to_string(f).unwrap()));
    }
    let manual =
        numbers_in_manual_list(&std::fs::read_to_string(root().join("docs/spec/verifica-manuale.md")).unwrap());
    let missing: Vec<u32> = (1..=LAST_REQ).filter(|n| !tested.contains(n) && !manual.contains(n)).collect();
    assert!(missing.is_empty(), "requirements without a test or a manual check: {missing:?}");
}

#[test]
fn req_203_the_check_reads_names_and_ranges() {
    let names = numbers_in_test_names(
        "#[test]\nfn req_3_req_5_req_10_x() {}\nfn req_206_ok() {}\nfn req_x() {}\nfn helper_req_7() {}",
    );
    assert_eq!(names, BTreeSet::from([3, 5, 10, 206]));
    let manual = numbers_in_manual_list("| REQ-138 - REQ-142 | a |\n| REQ-76, REQ-77 | b |\n| x | REQ-9 |\n");
    assert_eq!(manual, BTreeSet::from([76, 77, 138, 139, 140, 141, 142]));
}

#[test]
fn req_200_the_program_is_written_in_rust() {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).unwrap();
    for c in ["crates/ctop-core", "crates/ctop-engine", "crates/ctop-rs"] {
        assert!(manifest.contains(c), "{c}");
        assert!(root().join(c).join("Cargo.toml").is_file());
    }
    let mut files = Vec::new();
    rust_files(&root().join("crates"), &mut files);
    assert!(files.len() > 50);
}
