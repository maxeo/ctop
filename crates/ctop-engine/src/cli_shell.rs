//! La shell su Windows (REQ-154): `docker exec -it -- <id> <comando>`, o `podman` se nel PATH c'è solo
//! Podman; se `DOCKER_HOST` non è impostata, al comando `docker` si passa l'indirizzo del motore usato dal
//! programma. Il processo usa la console del programma, lasciata alla shell con `ShellTty::begin`.

use std::path::Path;
use std::process::Command;

use ctop_core::engine::{ShellCommand, ShellError, ShellExec, ShellTty};

/// Il comando che apre la shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cli {
    Docker,
    Podman,
}

impl Cli {
    pub fn program(self) -> &'static str {
        match self {
            Cli::Docker => "docker",
            Cli::Podman => "podman",
        }
    }
}

/// Il comando da usare: `docker` se c'è, altrimenti `podman`; `None` se non c'è nessuno dei due (REQ-154).
pub fn pick_cli(in_path: impl Fn(&str) -> bool) -> Option<Cli> {
    [Cli::Docker, Cli::Podman].into_iter().find(|c| in_path(c.program()))
}

/// Vero se `name` (con una delle estensioni `exts`, o senza) è un file in una delle cartelle di `path`.
pub fn find_in_path(name: &str, path: &str, exts: &[String], exists: impl Fn(&Path) -> bool) -> bool {
    std::env::split_paths(path)
        .any(|dir| exists(&dir.join(name)) || exts.iter().any(|e| exists(&dir.join(format!("{name}{e}")))))
}

/// Programma, argomenti e variabili da aggiungere per aprire la shell (REQ-154).
pub fn cli_command(
    cli: Cli,
    id: &str,
    command: &ShellCommand,
    endpoint: &str,
    docker_host_set: bool,
) -> (String, Vec<String>, Vec<(String, String)>) {
    let mut args = vec!["exec".to_string(), "-it".to_string(), "--".to_string(), id.to_string()];
    args.extend(command.argv.iter().cloned());
    let env = if cli == Cli::Docker && !docker_host_set && !endpoint.is_empty() {
        vec![("DOCKER_HOST".to_string(), endpoint.to_string())]
    } else {
        Vec::new()
    };
    (cli.program().to_string(), args, env)
}

/// La shell aperta con il comando `docker` o `podman`.
pub struct CliShell {
    pub id: String,
    /// L'indirizzo del motore usato dal programma.
    pub endpoint: String,
}

impl ShellExec for CliShell {
    fn run(&mut self, command: &ShellCommand, tty: &mut dyn ShellTty) -> Result<i32, ShellError> {
        let path = std::env::var("PATH").unwrap_or_default();
        let exts: Vec<String> = std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".to_string())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_lowercase)
            .collect();
        let cli = pick_cli(|name| find_in_path(name, &path, &exts, |p| p.is_file())).ok_or(ShellError::NoCli)?;
        let docker_host_set = std::env::var("DOCKER_HOST").is_ok_and(|v| !v.is_empty());
        let (program, args, env) = cli_command(cli, &self.id, command, &self.endpoint, docker_host_set);
        tty.begin().map_err(|e| ShellError::Refused(e.to_string()))?;
        let status =
            Command::new(program).args(args).envs(env).status().map_err(|e| ShellError::Refused(e.to_string()))?;
        Ok(status.code().unwrap_or(-1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd() -> ShellCommand {
        ShellCommand { argv: vec!["/bin/bash".into(), "-l".into()], name: "/bin/bash".into() }
    }

    #[test]
    fn req_154_docker_exec_with_the_engine_address_when_docker_host_is_unset() {
        let (p, args, env) = cli_command(Cli::Docker, "abc", &cmd(), "npipe:////./pipe/docker_engine", false);
        assert_eq!(p, "docker");
        assert_eq!(args, vec!["exec", "-it", "--", "abc", "/bin/bash", "-l"]);
        assert_eq!(env, vec![("DOCKER_HOST".to_string(), "npipe:////./pipe/docker_engine".to_string())]);
        let (_, _, env) = cli_command(Cli::Docker, "abc", &cmd(), "npipe:////./pipe/docker_engine", true);
        assert!(env.is_empty(), "DOCKER_HOST già impostata: non si tocca");
    }

    #[test]
    fn req_154_podman_only_when_docker_is_missing_and_none_without_both() {
        assert_eq!(pick_cli(|n| n == "docker" || n == "podman"), Some(Cli::Docker));
        assert_eq!(pick_cli(|n| n == "podman"), Some(Cli::Podman));
        assert_eq!(pick_cli(|_| false), None);
        let (p, _, env) = cli_command(Cli::Podman, "abc", &cmd(), "npipe:////./pipe/podman", false);
        assert_eq!((p.as_str(), env.len()), ("podman", 0));
    }

    #[test]
    fn req_154_path_lookup_with_extensions() {
        let path = std::env::join_paths(["/a", "/b"]).unwrap();
        let path = path.to_string_lossy();
        let exts = vec![".exe".to_string()];
        assert!(find_in_path("docker", &path, &exts, |p| p == Path::new("/b").join("docker.exe")));
        assert!(!find_in_path("podman", &path, &exts, |p| p == Path::new("/b").join("docker.exe")));
    }
}
