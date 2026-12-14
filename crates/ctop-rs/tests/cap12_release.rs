//! Capitolo 12 e 9, file di release (REQ-177, REQ-178, REQ-201, REQ-202): il workflow di release produce i sei
//! eseguibili con i nomi che gli installatori scaricano, `sha256sums.txt` e l'immagine container. Il workflow
//! non si esegue qui: si controlla il suo contenuto; la build vera per ogni piattaforma è in verifica-manuale.

use std::path::PathBuf;

fn read(rel: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn req_177_req_201_six_release_files_and_checksums() {
    let wf = read(".github/workflows/release.yml");
    for (target, suffix) in [
        ("x86_64-unknown-linux-musl", "linux-amd64"),
        ("aarch64-unknown-linux-musl", "linux-arm64"),
        ("arm-unknown-linux-musleabihf", "linux-arm"),
        ("x86_64-apple-darwin", "darwin-amd64"),
        ("aarch64-apple-darwin", "darwin-arm64"),
        ("x86_64-pc-windows-msvc", "windows-amd64"),
    ] {
        // un target principale (`target:`/`suffix:`) o il secondo della stessa macchina (`also:`/`also_suffix:`)
        let main = wf.lines().find(|l| l.contains(&format!("target: {target},")));
        let also = wf.lines().find(|l| l.contains(&format!("also: {target},")));
        match (main, also) {
            (Some(line), _) => assert!(line.contains(&format!(" suffix: {suffix}")), "{line}"),
            (None, Some(line)) => assert!(line.contains(&format!("also_suffix: {suffix}")), "{line}"),
            (None, None) => panic!("{target}"),
        }
    }
    // macOS: una sola macchina compila i due target
    assert!(
        wf.contains("cp \"target/${{ matrix.also }}/release/ctop\" \"dist/ctop-$VERSION-${{ matrix.also_suffix }}\"")
    );
    assert!(wf.contains("\"dist/ctop-$VERSION-${{ matrix.suffix }}${{ matrix.ext }}\""));
    assert!(wf.contains("ext: .exe"));
    assert!(wf.contains("sha256sum ctop-* > sha256sums.txt"));
    // gli installatori scaricano gli stessi nomi
    assert!(read("install.sh").contains("FILE=\"$PROG-$VERSION-$OS-$ARCH\""));
    assert!(read("install.ps1").contains("$file = \"ctop-$Version-windows-$arch.exe\""));
}

#[test]
fn req_202_static_executables() {
    let cfg = read(".cargo/config.toml");
    assert!(cfg.contains("[target.x86_64-pc-windows-msvc]") && cfg.contains("+crt-static"));
    assert!(cfg.contains("arm1176jzf-s"), "ARMv6 build for Raspberry Pi Zero and 1");
    let wf = read(".github/workflows/release.yml");
    let linux: Vec<&str> = wf.lines().filter(|l| l.contains("target:") && l.contains("-linux-")).collect();
    assert_eq!(linux.len(), 3, "amd64, arm64 e arm");
    assert!(linux.iter().all(|l| l.contains("-unknown-linux-musl")), "Linux solo musl: {linux:?}");
}

#[test]
fn req_178_container_image_for_amd64_and_arm64() {
    let wf = read(".github/workflows/release.yml");
    assert!(wf.contains("platforms: linux/amd64,linux/arm64"));
    // `latest` solo per le release stabili (REQ-227)
    assert!(
        wf.contains("${{ !contains(github.ref_name, '-') && format('ghcr.io/{0}:latest', github.repository) || '' }}")
    );
    let df = read("Dockerfile");
    assert!(df.contains("FROM scratch") && df.contains("ENTRYPOINT [\"/ctop\"]"));
}

#[test]
fn req_227_a_tag_with_a_dash_is_a_beta_pre_release() {
    let wf = read(".github/workflows/release.yml");
    assert!(wf.contains("prerelease: ${{ contains(github.ref_name, '-') }}"));
    // la versione del tag deve essere quella del workspace, beta compresa
    assert!(wf.contains("grep -q \"^version = \\\"$VERSION\\\"\" Cargo.toml"));
    assert!(read("Cargo.toml").contains("version = \"0.9.0-beta3\""), "la beta in uscita");
}
