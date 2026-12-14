//! Capitolo 8, opzioni della riga di comando e file di configurazione (REQ-14, REQ-156 - REQ-167).
//! I codici di uscita e i testi dell'eseguibile vero sono verificati anche in `crates/ctop-rs/tests/cli.rs`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::rc::Rc;

use ctop_core::cli::{ArgError, ExitPlan, RunPlan, Startup, StartupInput, help_text, parse_args, startup};
use ctop_core::config::{
    Column, ConfigFs, FileValues, SaveError, Settings, config_path, load_settings, parse_columns, parse_file,
    save_settings, save_status, serialize,
};
use ctop_core::env::EnvVars;
use ctop_core::i18n::{Lang, LangSource};

const CONNECTORS: [&str; 3] = ["docker", "mock", "podman"];

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn run_with(list: &[&str], env: &EnvVars, file: Option<&FileValues>) -> Startup {
    let a = args(list);
    startup(&StartupInput {
        args: &a,
        env,
        file,
        system_lang: None,
        connectors: &CONNECTORS,
        prog: "ctop-rs",
        version: "0.1.0",
        build: "abc123",
    })
}

fn run(list: &[&str]) -> Startup {
    run_with(list, &EnvVars::new(), None)
}

fn exit_of(s: Startup) -> ExitPlan {
    match s {
        Startup::Exit(e) => e,
        other => panic!("atteso un'uscita, ottenuto {other:?}"),
    }
}

fn plan_of(s: Startup) -> RunPlan {
    match s {
        Startup::Run(p) => *p,
        other => panic!("atteso l'avvio, ottenuto {other:?}"),
    }
}

#[test]
fn req_14_unknown_connector_exits_1_with_exact_message() {
    let e = exit_of(run(&["-connector", "pippo"]));
    assert_eq!(e.stderr, "error: invalid connector type \"pippo\"\n");
    assert_eq!(e.code, 1);
    assert!(e.stdout.is_empty());
}

#[test]
fn req_156_every_option_with_one_or_two_dashes() {
    let one = parse_args(&args(&[
        "-a",
        "-f",
        "web",
        "-i",
        "-r",
        "-s",
        "cpu",
        "-connector",
        "mock",
        "-shell",
        "bash",
        "-lang",
        "it",
    ]))
    .unwrap();
    let two = parse_args(&args(&[
        "--a",
        "--f=web",
        "--i",
        "--r",
        "--s",
        "cpu",
        "--connector=mock",
        "--shell",
        "bash",
        "--lang=it",
    ]))
    .unwrap();
    assert_eq!(one, two);
    assert!(one.active_only && one.invert && one.reverse);
    assert_eq!(one.filter.as_deref(), Some("web"));
    assert_eq!(one.sort_field.as_deref(), Some("cpu"));
    assert_eq!(one.connector.as_deref(), Some("mock"));
    assert_eq!(one.shell.as_deref(), Some("bash"));
    assert_eq!(one.lang.as_deref(), Some("it"));
    assert!(parse_args(&args(&["-h"])).unwrap().help);
    assert!(parse_args(&args(&["--v"])).unwrap().version);
}

#[test]
fn req_156_update_as_first_argument_starts_update() {
    assert_eq!(run(&["update", "--check"]), Startup::Update { args: args(&["--check"]), lang: Lang::En });
}

#[test]
fn req_157_version_line_and_exit_0() {
    let e = exit_of(run(&["-v"]));
    assert_eq!(e.stdout, "ctop-rs version 0.1.0, build abc123\n");
    assert_eq!(e.code, 0);
    // -v non si traduce (REQ-220)
    let it = exit_of(run(&["-lang", "it", "-v"]));
    assert_eq!(it.stdout, "ctop-rs version 0.1.0, build abc123\n");
}

const HELP_EN: &str = "ctop-rs - interactive container viewer

usage: ctop-rs [options]
       ctop-rs update [--check] [--beta] [--install VERSION]
                               update to the latest release (--check: only tell,
                               --beta: betas included, --install: that version,
                               also an older one)

options:

  -a\tshow active containers only
  -connector string
    \tcontainer connector to use (default \"docker\")
  -f string
    \tfilter containers
  -h\tdisplay this help dialog
  -i\tinvert default colors
  -lang string
    \tinterface language (en, it)
  -r\treverse container sort order
  -s string
    \tselect container sort field
  -shell string
    \tshell to exec in containers (default: /bin/sh)
  -v\toutput version information and exit

available connectors: docker, mock, podman
";

#[test]
fn req_158_help_text_and_exit_0() {
    let e = exit_of(run(&["-h"]));
    assert_eq!(e.stdout, HELP_EN);
    assert_eq!(e.code, 0);
}

#[test]
fn req_158_req_16_connectors_listed_alphabetically_including_mock() {
    let h = help_text(Lang::En, "ctop-rs", &["podman", "mock", "docker"]);
    assert!(h.ends_with("available connectors: docker, mock, podman\n"));
}

#[test]
fn req_159_invalid_sort_field_exits_1_before_ui() {
    let e = exit_of(run(&["-s", "health"]));
    assert_eq!(e.stderr, "invalid sort field: health\n");
    assert_eq!(e.code, 1);
    for field in ["cpu", "id", "io", "mem", "mem %", "name", "net", "pids", "state", "uptime"] {
        assert_eq!(plan_of(run(&["-s", field])).settings.sort_field, field);
    }
}

#[test]
fn req_160_unknown_option_writes_error_and_options_and_exits_2() {
    let e = exit_of(run(&["-x"]));
    assert_eq!(e.code, 2);
    assert!(e.stderr.starts_with("flag provided but not defined: -x\nUsage of ctop-rs:\n  -a\tshow active"));
    assert!(e.stdout.is_empty());
    assert_eq!(exit_of(run(&["-s"])).stderr.lines().next(), Some("flag needs an argument: -s"));
    assert_eq!(exit_of(run(&["-a=forse"])).code, 2);
    assert_eq!(parse_args(&args(&["---a"])), Err(ArgError::BadSyntax("---a".to_string())));
}

#[test]
fn req_161_a_and_r_invert_the_configured_value() {
    let p = plan_of(run(&["-a", "-r"]));
    assert!(!p.settings.all_containers, "con i valori predefiniti -a mostra solo quelli in esecuzione");
    assert!(p.settings.sort_reversed);
    let file = FileValues {
        toggles: BTreeMap::from([("allContainers".to_string(), false), ("sortReversed".to_string(), true)]),
        ..Default::default()
    };
    let p = plan_of(run_with(&["-a", "-r"], &EnvVars::new(), Some(&file)));
    assert!(p.settings.all_containers);
    assert!(!p.settings.sort_reversed);
}

#[test]
fn req_162_precedence_options_env_file_defaults() {
    let file =
        FileValues { options: BTreeMap::from([("shell".to_string(), "/bin/bash".to_string())]), ..Default::default() };
    assert_eq!(plan_of(run_with(&[], &EnvVars::new(), None)).settings.shell, "/bin/sh");
    assert_eq!(plan_of(run_with(&[], &EnvVars::new(), Some(&file))).settings.shell, "/bin/bash");
    let env = EnvVars::new().with("CTOP_SHELL", "zsh");
    assert_eq!(plan_of(run_with(&[], &env, Some(&file))).settings.shell, "zsh");
    assert_eq!(plan_of(run_with(&["-shell", "fish"], &env, Some(&file))).settings.shell, "fish");
}

#[test]
fn req_163_config_path_xdg_and_home() {
    let home = EnvVars::new().with("HOME", "/home/u");
    assert_eq!(config_path(&home).as_deref(), Some("/home/u/.ctop"));
    let xdg = home.clone().with("XDG_SESSION_TYPE", "tty");
    assert_eq!(config_path(&xdg).as_deref(), Some("/home/u/.config/ctop/config"));
    let xdg_home = xdg.with("XDG_CONFIG_HOME", "/cfg");
    assert_eq!(config_path(&xdg_home).as_deref(), Some("/cfg/ctop/config"));
    assert_eq!(config_path(&EnvVars::new().with("XDG_CONFIG_HOME", "/cfg")), None, "senza HOME niente file");
}

const CTOP_FILE: &str = r#"[options]
  columns = "name, cpu,,mem ,unknown"
  filterStr = "web"
  shell = "/bin/bash"
  sortField = "cpu"

[toggles]
  allContainers = false
  enableHeader = false
  fullRowCursor = false
  sortReversed = true
"#;

#[test]
fn req_164_file_written_by_ctop_is_read_unchanged() {
    let values = parse_file(CTOP_FILE).unwrap();
    let mut s = Settings::default();
    ctop_core::config::apply_file(&mut s, &values);
    assert_eq!(s.filter, "web");
    assert_eq!(s.shell, "/bin/bash");
    assert_eq!(s.sort_field, "cpu");
    assert!(!s.all_containers && !s.enable_header && !s.full_row_cursor && s.sort_reversed);
    assert_eq!(s.lang, "");
}

#[test]
fn req_164_defaults() {
    let s = Settings::default();
    assert_eq!(s.filter, "");
    assert_eq!(s.sort_field, "state");
    assert_eq!(ctop_core::config::columns_value(&s.columns), "status,name,id,cpu,mem,net,io,pids,uptime");
    assert_eq!(s.shell, "/bin/sh");
    assert_eq!(s.lang, "");
    assert!(!s.sort_reversed && s.all_containers && s.full_row_cursor && s.enable_header);
}

#[test]
fn req_164_file_with_lang_keeps_ctop_layout() {
    let s = Settings { lang: "it".to_string(), ..Default::default() };
    let text = serialize(&s);
    assert_eq!(
        text,
        "[options]\n  columns = \"status,name,id,cpu,mem,net,io,pids,uptime\"\n  filterStr = \"\"\n  lang = \"it\"\n  shell = \"/bin/sh\"\n  sortField = \"state\"\n\n[toggles]\n  allContainers = true\n  enableHeader = true\n  fullRowCursor = true\n  sortReversed = false\n"
    );
    let back = parse_file(&text).unwrap();
    assert_eq!(back.options.get("lang").map(String::as_str), Some("it"));
}

#[derive(Default)]
struct MemFs {
    files: RefCell<BTreeMap<String, String>>,
    dirs: RefCell<Vec<String>>,
    fail_dir: bool,
}

struct MemFile(Rc<RefCell<Vec<u8>>>);

impl io::Write for MemFile {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

thread_local! {
    static LAST: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
}

impl ConfigFs for MemFs {
    fn read_to_string(&self, path: &str) -> io::Result<String> {
        self.files.borrow().get(path).cloned().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    fn dir_exists(&self, dir: &str) -> bool {
        self.dirs.borrow().iter().any(|d| d == dir)
    }
    fn create_dir_all(&self, dir: &str) -> io::Result<()> {
        if self.fail_dir {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "permission denied"));
        }
        self.dirs.borrow_mut().push(dir.to_string());
        Ok(())
    }
    fn remove_file(&self, path: &str) -> io::Result<()> {
        self.files.borrow_mut().remove(path).map(|_| ()).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    fn create_private(&self, path: &str) -> io::Result<Box<dyn io::Write>> {
        self.files.borrow_mut().insert(path.to_string(), String::new());
        let buf = LAST.with(|l| {
            l.borrow_mut().clear();
            l.clone()
        });
        Ok(Box::new(MemFile(buf)))
    }
}

#[test]
fn req_165_missing_or_unreadable_file_gives_defaults_without_messages() {
    let env = EnvVars::new().with("HOME", "/home/u");
    let fs = MemFs::default();
    assert_eq!(load_settings(&fs, &env).0, Settings::default());
    fs.files.borrow_mut().insert("/home/u/.ctop".to_string(), "[options]\n  shell = 3\n".to_string());
    assert_eq!(
        load_settings(&fs, &env).0,
        Settings::default(),
        "un valore di tipo sbagliato rende il file illeggibile"
    );
    fs.files.borrow_mut().insert(
        "/home/u/.ctop".to_string(),
        "[options]\n  foo = \"x\"\n  shell = \"zsh\"\n[other]\n  a = 1\n".to_string(),
    );
    assert_eq!(load_settings(&fs, &env).0.shell, "zsh", "chiavi e tabelle sconosciute ignorate");
}

#[test]
fn req_166_columns_option_spaces_empty_entries_order_and_unknown_names() {
    let cols = parse_columns(" name , cpu,,mem ,unknown,cpu");
    let visible: Vec<Column> = cols.iter().filter(|c| c.visible).map(|c| c.column).collect();
    assert_eq!(visible, vec![Column::Name, Column::Cpu, Column::Mem]);
    assert_eq!(cols.len(), 16, "le altre colonne ci sono, nascoste");
    let hidden: Vec<Column> = cols.iter().filter(|c| !c.visible).map(|c| c.column).collect();
    assert_eq!(hidden[0], Column::Status, "le nascoste nel loro ordine");
    assert_eq!(hidden[1], Column::Id);
}

#[test]
fn req_167_save_creates_dir_replaces_file_and_reports_path() {
    let env = EnvVars::new().with("HOME", "/home/u").with("XDG_RUNTIME_DIR", "/run/user/1000");
    let fs = MemFs::default();
    let s = Settings { filter: "db".to_string(), ..Default::default() };
    let result = save_settings(&fs, &env, &s);
    assert_eq!(result.as_deref(), Ok("/home/u/.config/ctop/config"));
    assert!(fs.dirs.borrow().contains(&"/home/u/.config/ctop".to_string()), "cartella creata");
    let written = LAST.with(|l| String::from_utf8(l.borrow().clone()).unwrap());
    assert!(written.contains("filterStr = \"db\""));
    assert_eq!(save_status(Lang::En, &result), ("wrote config to /home/u/.config/ctop/config".to_string(), false));
    assert_eq!(
        save_status(Lang::It, &result),
        ("configurazione scritta in /home/u/.config/ctop/config".to_string(), false)
    );
}

#[test]
fn req_167_save_errors_are_shown_in_red() {
    let fs = MemFs::default();
    let r = save_settings(&fs, &EnvVars::new(), &Settings::default());
    assert_eq!(r, Err(SaveError::HomeNotSet));
    assert_eq!(save_status(Lang::En, &r), ("$HOME not set".to_string(), true));
    let fs = MemFs { fail_dir: true, ..Default::default() };
    let r = save_settings(&fs, &EnvVars::new().with("HOME", "/h"), &Settings::default());
    assert_eq!(save_status(Lang::En, &r), ("failed to create config dir [/h]: permission denied".to_string(), true));
}

#[test]
fn req_209_req_212_language_option_in_startup() {
    let p = plan_of(run(&["-lang", "it_IT.UTF-8"]));
    assert_eq!((p.lang, p.lang_source), (Lang::It, LangSource::Flag));
    let e = exit_of(run(&["-lang", "xx"]));
    assert_eq!(e.stderr, "invalid language: xx (available: en, it)\n");
    assert_eq!(e.code, 1);
}
