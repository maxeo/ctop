//! Aiuti per provare `install.sh` e `install.ps1` senza rete: una cartella temporanea con un "web" finto (le
//! release come file), programmi finti (`curl`, `uname`, `podman`) e la cartella di destinazione.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

/// La radice del repository (dove stanno gli installatori).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Le cartelle del PATH di sistema senza quelle dove c'è già un `ctop` (quello installato davvero, o quello di
/// cargo in `target`): gli installatori cercano lì dove installare, e i test non devono mai sostituirlo.
pub fn path_without_ctop() -> Vec<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|p| !p.to_string_lossy().contains("target"))
        .filter(|p| !["ctop", "ctop.exe"].iter().any(|n| p.join(n).exists()))
        .collect()
}

/// Scrive un programma finto, eseguibile anche su Linux e macOS (altrimenti `sh` lo salta e usa quello vero).
pub fn write_program(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Il percorso con `/` (la shell di Git su Windows li accetta).
pub fn posix(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Una cartella temporanea vuota, cancellata alla fine.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let p = std::env::temp_dir().join(format!("ctop-test-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    pub fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// L'impronta SHA256 di un file, in esadecimale minuscolo.
pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Mette nel web finto la release `version` del repository con questi file e il loro `sha256sums.txt`
/// (`sums_override` sostituisce il contenuto di `sha256sums.txt`).
pub fn publish(web: &Path, repo: &str, version: &str, files: &[(&str, Vec<u8>)], sums_override: Option<&str>) {
    let dir = web.join("github.com").join(repo).join("releases").join("download").join(format!("v{version}"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut sums = String::new();
    for (name, data) in files {
        std::fs::write(dir.join(name), data).unwrap();
        sums.push_str(&format!("{}  {name}\n", sha256_hex(data)));
    }
    std::fs::write(dir.join("sha256sums.txt"), sums_override.unwrap_or(&sums)).unwrap();
}

/// Il programma `sh`, se c'è (su Windows quello di Git).
pub fn find_sh() -> Option<String> {
    // un percorso assoluto: su Linux il programma si cerca nel PATH dato al figlio, che in alcuni test è vuoto
    let mut candidates = vec!["/bin/sh".to_string(), "sh".to_string()];
    if cfg!(windows) {
        candidates.push(r"C:\Program Files\Git\bin\sh.exe".into());
        candidates.push(r"C:\Program Files\Git\usr\bin\sh.exe".into());
    }
    candidates.into_iter().find(|c| Command::new(c).args(["-c", "true"]).output().is_ok_and(|o| o.status.success()))
}

/// L'esito di uno script.
#[derive(Debug)]
pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Run {
    pub fn from(o: std::process::Output) -> Self {
        Run {
            code: o.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"),
            err: String::from_utf8_lossy(&o.stderr).replace("\r\n", "\n"),
        }
    }
}
