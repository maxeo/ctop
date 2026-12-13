//! Capitolo 9, `install.sh` (REQ-177, REQ-179 - REQ-187): lo script vero eseguito con `sh` (su Windows la
//! shell di Git), con `curl` e `uname` finti che leggono un web finto da una cartella. Senza `sh` i test si
//! saltano con un messaggio. Quello che resta (sistemi veri, `wget`, `sudo`, `doas`, socket di Podman veri) è
//! in `docs/spec/verifica-manuale.md`.

mod comune_installatori;

use std::path::Path;
use std::process::Command;

use comune_installatori::{Run, TempDir, find_sh, posix, publish, repo_root};

const REPO: &str = ctop_core::update::REPO;

/// `curl` finto: `-o FILE` scarica, senza `-o` scrive il file, `-fsSLI ... -w %{url_effective}` scrive
/// `$FAKE_LATEST` (il rinvio di `releases/latest`); un indirizzo che non c'è termina con 22 come `curl -f`.
const FAKE_CURL: &str = r#"#!/bin/sh
out=""; head=0; url=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift 2; continue ;;
    -w|--connect-timeout|--max-time|--retry|--speed-limit|--speed-time) shift 2; continue ;;
    -fsSLI) head=1 ;;
    -*) ;;
    *) url="$1" ;;
  esac
  shift
done
echo "$url" >> "$FAKE_WEB/requests.log"
if [ "$head" = 1 ]; then
  [ -n "${FAKE_LATEST:-}" ] || exit 22
  printf '%s' "$FAKE_LATEST"
  exit 0
fi
f="$FAKE_WEB/${url#https://}"
[ -f "$f" ] || exit 22
if [ -n "$out" ]; then cp "$f" "$out"; else cat "$f"; fi
"#;

const FAKE_UNAME: &str = "#!/bin/sh\ncase \"$1\" in -s) echo \"$FAKE_UNAME_S\";; -m) echo \"$FAKE_UNAME_M\";; *) echo \"$FAKE_UNAME_S\";; esac\n";

/// Un eseguibile finto della release `v`: scrive la riga di `-v` (REQ-157).
fn fake_binary(v: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho \"ctop-rs version {v}, build test\"\n").into_bytes()
}

struct Sandbox {
    sh: String,
    tmp: TempDir,
}

impl Sandbox {
    fn new(name: &str) -> Option<Self> {
        let Some(sh) = find_sh() else {
            eprintln!("sh not found: install.sh tests skipped");
            return None;
        };
        let tmp = TempDir::new(name);
        for d in ["bin", "web", "dest", "home"] {
            std::fs::create_dir_all(tmp.path(d)).unwrap();
        }
        std::fs::write(tmp.path("bin/curl"), FAKE_CURL).unwrap();
        std::fs::write(tmp.path("bin/uname"), FAKE_UNAME).unwrap();
        publish(&tmp.path("web"), REPO, "0.9.0", &[("ctop-rs-0.9.0-linux-amd64", fake_binary("0.9.0"))], None);
        Some(Sandbox { sh, tmp })
    }

    fn dest(&self) -> String {
        posix(&self.tmp.path("dest"))
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Run {
        let path = std::env::join_paths(
            std::iter::once(self.tmp.path("bin")).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let mut c = Command::new(&self.sh);
        c.arg(posix(&repo_root().join("install.sh")))
            .args(args)
            .env("PATH", path)
            .env("HOME", posix(&self.tmp.path("home")))
            .env("FAKE_WEB", posix(&self.tmp.path("web")))
            .env("FAKE_UNAME_S", "Linux")
            .env("FAKE_UNAME_M", "x86_64")
            .env_remove("CTOP_UPDATE")
            .env_remove("XDG_RUNTIME_DIR");
        for (k, v) in env {
            c.env(k, v);
        }
        Run::from(c.output().unwrap())
    }

    fn requests(&self) -> String {
        std::fs::read_to_string(self.tmp.path("web/requests.log")).unwrap_or_default()
    }
}

fn base(v: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{v}")
}

#[test]
fn req_179_options_errors_and_curl_or_wget() {
    let Some(s) = Sandbox::new("sh179") else { return };
    let r = s.run(&["--bogus"], &[]);
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("Usage: install.sh [options]"), "{}", r.err);
    assert!(r.err.ends_with("install.sh: unknown option: --bogus\n"), "{}", r.err);
    let h = s.run(&["-h"], &[]);
    assert_eq!(h.code, 0);
    for opt in ["-v, --version X", "-d, --dir DIR", "-a, --arch ARCH", "-r, --repo O/N", "--no-verify", "--uninstall"] {
        assert!(h.out.contains(opt), "{opt}");
    }
    // senza curl né wget: PATH con la sola cartella vuota
    let empty = s.tmp.path("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut c = Command::new(&s.sh);
    c.arg(posix(&repo_root().join("install.sh"))).env("PATH", &empty);
    let r = Run::from(c.output().unwrap());
    assert_eq!((r.code, r.err.as_str()), (1, "install.sh: curl or wget is required\n"));
}

#[test]
fn req_177_req_183_req_185_install_then_already_installed() {
    let Some(s) = Sandbox::new("sh183") else { return };
    let dest = s.dest();
    let r = s.run(&["--version", "0.9.0", "--dir", &dest], &[]);
    assert_eq!(r.code, 0, "{r:?}");
    let target = format!("{dest}/ctop-rs");
    let file = "ctop-rs-0.9.0-linux-amd64";
    assert_eq!(
        r.out,
        format!(
            "installing ctop-rs 0.9.0 (linux/amd64) into {target}\ndownloading {}/{file}\nctop-rs version 0.9.0, build test\nnote: {dest} is not in PATH\n",
            base("0.9.0")
        )
    );
    assert!(Path::new(&target).is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o755);
    }
    assert!(s.requests().contains(&format!("{}/sha256sums.txt", base("0.9.0"))));
    let again = s.run(&["-v", "0.9.0", "-d", &dest], &[]);
    assert_eq!(again.out, format!("ctop-rs 0.9.0 is already installed in {target}\n"));
    // una versione diversa già installata
    std::fs::write(&target, b"#!/bin/sh\necho \"ctop-rs version 0.8.0, build x\"\n").unwrap();
    let up = s.run(&["--version", "v0.9.0", "--dir", &dest], &[]);
    assert!(up.out.starts_with(&format!("updating {target}: 0.8.0 -> 0.9.0\n")), "{}", up.out);
}

#[test]
fn req_183_download_failed() {
    let Some(s) = Sandbox::new("sh183b") else { return };
    let r = s.run(&["--version", "0.9.1", "--dir", &s.dest()], &[]);
    assert_eq!(r.code, 1);
    let url = format!("{}/ctop-rs-0.9.1-linux-amd64", base("0.9.1"));
    assert!(r.err.ends_with(&format!("install.sh: download failed: {url}\n")), "{}", r.err);
    assert!(!s.tmp.path("dest/ctop-rs").exists());
}

#[test]
fn req_184_checksum_verification() {
    let Some(s) = Sandbox::new("sh184") else { return };
    let file = "ctop-rs-0.9.0-linux-amd64";
    let web = s.tmp.path("web");
    publish(&web, REPO, "0.9.0", &[(file, fake_binary("0.9.0"))], Some(&format!("{} *{file}\n", "0".repeat(64))));
    let r = s.run(&["--version", "0.9.0", "--dir", &s.dest()], &[]);
    assert_eq!(r.code, 1);
    let actual = comune_installatori::sha256_hex(&fake_binary("0.9.0"));
    assert!(
        r.err.ends_with(&format!(
            "install.sh: checksum mismatch for {file} (expected {}, got {actual})\n",
            "0".repeat(64)
        )),
        "{}",
        r.err
    );
    publish(&web, REPO, "0.9.0", &[(file, fake_binary("0.9.0"))], Some("abc  other-file\n"));
    let r = s.run(&["--version", "0.9.0", "--dir", &s.dest()], &[]);
    let msg = format!(
        "install.sh: {file} is not listed in {}/sha256sums.txt, so it cannot be verified (--no-verify installs it anyway)\n",
        base("0.9.0")
    );
    assert!(r.err.ends_with(&msg), "{}", r.err);
    assert!(!s.tmp.path("dest/ctop-rs").exists(), "nothing installed on error");
    let ok = s.run(&["--version", "0.9.0", "--dir", &s.dest(), "--no-verify"], &[]);
    assert_eq!(ok.code, 0, "{ok:?}");
}

#[test]
fn req_180_target_directory() {
    let Some(s) = Sandbox::new("sh180") else { return };
    // ~/ espanso
    let r = s.run(&["--version", "0.9.0", "--dir", "~/bin"], &[]);
    assert_eq!(r.code, 0, "{r:?}");
    assert!(s.tmp.path("home/bin/ctop-rs").is_file());
    // senza --dir: dove ctop-rs è già nel PATH
    let dirs = [s.tmp.path("home/bin"), s.tmp.path("bin")];
    let path = std::env::join_paths(dirs.into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())))
        .unwrap();
    let r = s.run(&["--version", "0.9.0"], &[("PATH", &path.to_string_lossy())]);
    // la shell di Git scrive la cartella a modo suo (/tmp/...): conta che sia quella dove ctop-rs è nel PATH
    assert!(r.out.starts_with("ctop-rs 0.9.0 is already installed in "), "{}", r.out);
    assert!(r.out.ends_with("/home/bin/ctop-rs\n"), "{}", r.out);
}

#[test]
fn req_181_platform_and_architecture() {
    let Some(s) = Sandbox::new("sh181") else { return };
    let dest = s.dest();
    let a = ["--version", "0.9.0", "--dir", dest.as_str()];
    let err = |env: &[(&str, &str)], extra: &[&str]| {
        let mut args = a.to_vec();
        args.extend_from_slice(extra);
        let r = s.run(&args, env);
        assert_eq!(r.code, 1, "{r:?}");
        r.err
    };
    assert_eq!(
        err(&[("FAKE_UNAME_S", "MINGW64_NT-10.0")], &[]),
        "install.sh: unsupported OS: MINGW64_NT-10.0 (Windows: use install.ps1 in PowerShell, see the README)\n"
    );
    assert_eq!(
        err(&[("FAKE_UNAME_M", "riscv64")], &[]),
        "install.sh: unsupported architecture: riscv64 (override with --arch)\n"
    );
    assert_eq!(err(&[], &["--arch", "x86"]), "install.sh: unsupported --arch: x86 (amd64, arm64 or arm)\n");
    assert_eq!(err(&[("FAKE_UNAME_S", "Darwin")], &["-a", "arm"]), "install.sh: no darwin/arm build\n");
    // armv7l e aarch64 scelgono i file linux-arm e linux-arm64
    for (m, file) in
        [("armv7l", "linux-arm"), ("armv6l", "linux-arm"), ("aarch64", "linux-arm64"), ("amd64", "linux-amd64")]
    {
        let r = s.run(&a, &[("FAKE_UNAME_M", m)]);
        assert!(
            r.err.contains(&format!("ctop-rs-0.9.0-{file}")) || r.out.contains(&format!("ctop-rs-0.9.0-{file}")),
            "{m}: {r:?}"
        );
    }
}

#[test]
fn req_182_latest_release_lookup() {
    let Some(s) = Sandbox::new("sh182") else { return };
    let dest = s.dest();
    let latest = format!("https://github.com/{REPO}/releases/tag/v0.9.0");
    let r = s.run(&["--dir", &dest], &[("FAKE_LATEST", &latest)]);
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        r.out.starts_with(&format!("looking up the latest release of {REPO}...\ninstalling ctop-rs 0.9.0")),
        "{}",
        r.out
    );
    // senza rinvio: l'API
    let api = s.tmp.path(&format!("web/api.github.com/repos/{REPO}/releases"));
    std::fs::create_dir_all(&api).unwrap();
    std::fs::write(
        api.join("latest"),
        "{\n  \"url\": \"x\",\n  \"tag_name\": \"v0.9.0\",\n  \"name\": \"v0.9.0\"\n}\n",
    )
    .unwrap();
    let r = s.run(&["--dir", &dest], &[]);
    assert_eq!(
        r.out,
        format!("looking up the latest release of {REPO}...\nctop-rs 0.9.0 is already installed in {dest}/ctop-rs\n")
    );
    std::fs::remove_file(api.join("latest")).unwrap();
    let r = s.run(&["--dir", &dest], &[]);
    assert_eq!(r.code, 1);
    assert!(r.err.ends_with(&format!(
        "install.sh: could not determine the latest release of {REPO} (is github.com reachable? or pass --version)\n"
    )));
}

#[test]
fn req_186_podman_note_only_on_first_install() {
    let Some(s) = Sandbox::new("sh186") else { return };
    std::fs::write(s.tmp.path("bin/podman"), "#!/bin/sh\nexit 0\n").unwrap();
    let uid = Run::from(Command::new(&s.sh).args(["-c", "id -u"]).output().unwrap()).out.trim().to_string();
    let r = s.run(&["--version", "0.9.0", "--dir", &s.dest()], &[]);
    if uid == "0" || Path::new("/var/run/docker.sock").exists() || Path::new("/run/podman/podman.sock").exists() {
        eprintln!("root or engine sockets on this machine: note checked by hand");
        return;
    }
    assert!(
        r.out.ends_with(&format!(
            "note: Podman found but its API socket /run/user/{uid}/podman/podman.sock is missing; enable it with:\n  systemctl --user enable --now podman.socket\n"
        )),
        "{}",
        r.out
    );
    std::fs::remove_file(s.tmp.path("dest/ctop-rs")).unwrap();
    let up = s.run(&["--version", "0.9.0", "--dir", &s.dest()], &[("CTOP_UPDATE", "1")]);
    assert!(!up.out.contains("note: Podman"), "{}", up.out);
}

#[test]
fn req_187_uninstall() {
    let Some(s) = Sandbox::new("sh187") else { return };
    let dest = s.dest();
    assert_eq!(s.run(&["--version", "0.9.0", "--dir", &dest], &[]).code, 0);
    let r = s.run(&["--uninstall", "--dir", &dest], &[]);
    assert_eq!((r.code, r.out.as_str()), (0, format!("removed {dest}/ctop-rs\n").as_str()));
    let r = s.run(&["--uninstall", "--dir", &dest], &[]);
    assert_eq!((r.code, r.err.as_str()), (1, format!("install.sh: ctop-rs not found in {dest}\n").as_str()));
}

#[test]
fn req_168_installers_default_to_the_same_repository() {
    let sh = std::fs::read_to_string(repo_root().join("install.sh")).unwrap();
    let ps = std::fs::read_to_string(repo_root().join("install.ps1")).unwrap();
    assert!(sh.contains(&format!("REPO=\"{REPO}\"")));
    assert!(ps.contains(&format!("'{REPO}'")));
    assert!(ps.is_ascii(), "install.ps1 stays ASCII for Windows PowerShell 5.1");
}
