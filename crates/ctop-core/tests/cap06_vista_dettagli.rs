//! Capitolo 6, vista di dettaglio: disposizione, sezioni e contenuto dei dettagli (REQ-134, REQ-135,
//! REQ-138 - REQ-143, REQ-146, REQ-193, REQ-214). Ogni test in tutte le lingue.

mod comune_singola;

use comune_singola::*;
use ctop_core::app::Key;
use ctop_core::engine::EngineEvent;
use ctop_core::i18n::Lang;
use ctop_core::model::ContainerDetails;
use ctop_core::screens::single::{PanelId, detail_sections};
use ctop_core::testkit::{Harness, assert_shows, fg_at, find_text, for_each_lang, nextcloud_details, row_text};
use ratatui::style::{Color, Modifier};

/// Le righe `nome = valore` della sezione `title` del dettaglio del pannello `p`, come le costruisce la vista.
fn section(h: &Harness, p: PanelId, title: &str) -> Vec<(String, String)> {
    let mut v = view(h).clone();
    v.sel = Some(p);
    let c = h.app.containers.iter().find(|c| c.id == v.id).unwrap();
    let secs = detail_sections(h.app.lang, c, &v);
    secs.into_iter().find(|s| s.title == title).map(|s| s.rows).unwrap_or_default()
}

fn titles(h: &Harness, p: PanelId) -> Vec<String> {
    let mut v = view(h).clone();
    v.sel = Some(p);
    let c = h.app.containers.iter().find(|c| c.id == v.id).unwrap();
    detail_sections(h.app.lang, c, &v).into_iter().map(|s| s.title).collect()
}

fn get<'a>(rows: &'a [(String, String)], key: &str) -> Option<&'a str> {
    rows.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Sostituisce i dettagli della vista.
fn with_details(h: &mut Harness, f: impl FnOnce(&mut ContainerDetails)) {
    let mut d = nextcloud_details();
    f(&mut d);
    let id = view(h).id.clone();
    h.engine(EngineEvent::Details { id, result: Ok(Some(Box::new(d))) });
}

#[test]
fn req_134_detail_layout_header_chart_two_fifths_and_list() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Down, Key::Enter]);
        let buf = h.render(W, H);
        assert_eq!(row_text(&buf, 0).chars().nth(2), Some('n'), "l'intestazione resta in alto");
        let (_, cy) = find_text(&buf, "┌CPU").unwrap();
        let (_, ly) = find_text(&buf, it_en(lang, "┌CPU details (", "┌Dettagli CPU (")).unwrap();
        assert_eq!(cy, 7);
        assert_eq!(ly - cy, 12, "2/5 di 31 righe libere");
        let w = row_text(&buf, cy).chars().take_while(|c| *c != '┐').count() + 1;
        assert_eq!(w, W as usize, "a tutta larghezza");
        // l'intestazione ha solo l'elenco; Env tutto lo spazio con i valori a capo
        h.keys(&[Key::Left]);
        let buf = h.render(W, H);
        assert!(find_text(&buf, it_en(lang, "┌Container details (", "┌Dettagli Container (")).unwrap().1 == 7);
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Enter]);
        for _ in 0..5 {
            h.key(Key::Right);
        }
        let buf = h.render(W, H);
        assert_eq!(find_text(&buf, "┌Env (16)").unwrap().1, 7);
        assert_shows(&buf, "documenti.casa-rossi.it localhost");
        // altezza del grafico tra 6 e 18
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Down, Key::Enter]);
        let buf = h.render(W, 80);
        let (_, cy) = find_text(&buf, "┌CPU").unwrap();
        let (_, ly) = find_text(&buf, it_en(lang, "┌CPU details", "┌Dettagli CPU")).unwrap();
        assert_eq!(ly - cy, 18);
    });
}

#[test]
fn req_135_section_titles_yellow_bold_blank_line_between_empty_rows_hidden() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Enter]);
        let buf = h.render(W, H);
        let state = it_en(lang, "State", "Stato");
        let (x, y) = find_text(&buf, &format!("│ {state} ")).map(|(x, y)| (x + 2, y)).unwrap();
        assert_eq!(fg_at(&buf, x, y), Color::Yellow);
        assert!(buf.cell((x, y)).unwrap().modifier.contains(Modifier::BOLD));
        assert_eq!(row_text(&buf, y - 1).trim_matches(|c| c == '│' || c == ' '), "", "riga vuota prima");
        // error ed exit code vuoti non compaiono
        let st = section(&h, PanelId::Container, state);
        assert!(get(&st, it_en(lang, "error", "errore")).is_none());
        assert!(get(&st, it_en(lang, "finished", "terminato")).is_none(), "in esecuzione");
    });
}

#[test]
fn req_138_req_193_container_detail_sections_and_rows() {
    for_each_lang(|lang| {
        let h = open(lang);
        let t = |en, it| it_en(lang, en, it).to_string();
        assert_eq!(
            titles(&h, PanelId::Container),
            vec![
                t("Container", "Container"),
                t("State", "Stato"),
                t("Process", "Processo"),
                t("Health", "Salute"),
                t("Security", "Sicurezza"),
                t("Logging", "Log"),
                t("Labels", "Etichette"),
            ]
        );
        let general = section(&h, PanelId::Container, "Container");
        let keys: Vec<&str> = general.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            match lang {
                Lang::It => vec!["nome", "id", "immagine", "id immagine", "piattaforma", "creato", "hostname"],
                _ => vec!["name", "id", "image", "image id", "platform", "created", "hostname"],
            }
        );
        assert_eq!(get(&general, "hostname"), Some("nextcloud.homelab.lan"));
        assert_eq!(general[5].1, "2026-11-26 07:44:03", "data nella forma 2026-11-17 08:49:09");
        let st = section(&h, PanelId::Container, &t("State", "Stato"));
        assert_eq!(get(&st, &t("pid on host", "pid sull'host")), Some("284113"));
        assert_eq!(get(&st, &t("restart policy", "politica di riavvio")), Some("unless-stopped"));
        let pr = section(&h, PanelId::Container, &t("Process", "Processo"));
        assert_eq!(get(&pr, &t("command", "comando")), Some("/entrypoint.sh apache2-foreground"));
        assert!(get(&pr, "cmd").is_some(), "cmd diverso da command");
        let he = section(&h, PanelId::Container, &t("Health", "Salute"));
        assert_eq!(get(&he, &t("check", "controllo")), Some("\"curl -fsS http://localhost/status.php || exit 1\""));
        assert_eq!(get(&he, &t("last check", "ultimo controllo")), Some("2026-11-26 21:13:50"));
        let lg = section(&h, PanelId::Container, "Log")
            .into_iter()
            .chain(section(&h, PanelId::Container, "Logging"))
            .collect::<Vec<_>>();
        let opts: Vec<&str> = lg.iter().map(|(k, _)| k.as_str()).filter(|k| k.starts_with("max")).collect();
        assert_eq!(opts, vec!["max-file", "max-size"], "opzioni del driver in ordine");
        let labels = section(&h, PanelId::Container, &t("Labels", "Etichette"));
        assert_eq!(labels[0].0, "com.docker.compose.project", "in ordine alfabetico");
        assert_eq!(get(&labels, "traefik.http.middlewares.nc-auth.basicauth.users"), Some("[REDACTED]"));
        // fermo, ucciso per memoria, restart policy con limite, senza controllo di salute
        let mut h = open_on(lang, "nextcloud-cron", 0, false);
        with_details(&mut h, |d| {
            d.exit_code = Some(137);
            d.oom_killed = true;
            d.restart_policy = "on-failure".into();
            d.restart_max = 7;
            d.health = None;
            d.tty = true;
            d.privileged = true;
        });
        let st = section(&h, PanelId::Container, &t("State", "Stato"));
        assert_eq!(get(&st, &t("exit code", "codice di uscita")), Some("137"));
        assert_eq!(get(&st, &t("OOM killed", "terminato per OOM")), Some(it_en(lang, "yes", "sì")));
        assert_eq!(
            get(&st, &t("restart policy", "politica di riavvio")),
            Some(it_en(lang, "on-failure (max 7 retries)", "on-failure (al massimo 7 tentativi)"))
        );
        assert!(get(&st, &t("pid on host", "pid sull'host")).is_none());
        let he = section(&h, PanelId::Container, &t("Health", "Salute"));
        assert_eq!(he, vec![(t("status", "stato"), t("N/A (no healthcheck)", "N/D (nessun controllo)"))]);
        let pr = section(&h, PanelId::Container, &t("Process", "Processo"));
        assert_eq!(get(&pr, "tty"), Some(it_en(lang, "yes", "sì")));
        with_details(&mut h, |d| d.restart_policy.clear());
        let st = section(&h, PanelId::Container, &t("State", "Stato"));
        assert_eq!(get(&st, &t("restart policy", "politica di riavvio")), Some("no"));
    });
}

#[test]
fn req_139_req_143_cpu_detail_usage_periods_and_limits() {
    for_each_lang(|lang| {
        let h = open(lang);
        let usage = section(&h, PanelId::Cpu, it_en(lang, "Usage", "Uso"));
        assert_eq!(usage[0], (it_en(lang, "now", "ora").into(), "10%".into()));
        assert_eq!(get(&usage, it_en(lang, "host CPUs", "CPU dell'host")), Some("8"));
        assert_eq!(usage[2].0, it_en(lang, "last minute", "ultimo minuto"));
        assert_eq!(usage[3].0, it_en(lang, "last 1m30s", "ultimi 1m30s"));
        assert!(usage[2].1.starts_with(it_en(lang, "avg ", "media ")));
        assert_eq!(usage.len(), 4, "i periodi più lunghi non compaiono");
        let limits = section(&h, PanelId::Cpu, it_en(lang, "Limits", "Limiti"));
        assert_eq!(get(&limits, "CPUs").or(get(&limits, "CPU")), Some("2"));
        assert_eq!(get(&limits, it_en(lang, "pids limit", "limite pid")), Some("2048"));
        let mut h = open(lang);
        with_details(&mut h, |d| {
            d.nano_cpus = 0;
            d.cpu_quota = 50_000;
            d.cpu_period = 100_000;
        });
        let limits = section(&h, PanelId::Cpu, it_en(lang, "Limits", "Limiti"));
        assert_eq!(limits[0].1, "0.50 (quota)");
        with_details(&mut h, |d| d.nano_cpus = 0);
        let limits = section(&h, PanelId::Cpu, it_en(lang, "Limits", "Limiti"));
        assert_eq!(limits[0].1, it_en(lang, "no limit", "nessun limite"));
    });
}

#[test]
fn req_140_mem_detail() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let usage = section(&h, PanelId::Mem, it_en(lang, "Usage", "Uso"));
        assert_eq!(usage[0].1, "689M");
        assert_eq!(usage[1].1, "2G");
        assert_eq!(usage[2], (it_en(lang, "used of limit", "usata del limite").into(), "33.6%".into()));
        let limits = section(&h, PanelId::Mem, it_en(lang, "Limits", "Limiti"));
        assert_eq!(limits[0].1, "2G");
        assert_eq!(limits[1].1, it_en(lang, "none", "nessuna"), "riserva");
        assert_eq!(limits[2].1, it_en(lang, "unlimited", "illimitata"));
        with_details(&mut h, |d| {
            d.memory = 0;
            d.memory_reservation = 256 << 20;
            d.memory_swap = 1 << 30;
            d.swappiness = Some(0);
        });
        let limits = section(&h, PanelId::Mem, it_en(lang, "Limits", "Limiti"));
        let vals: Vec<&str> = limits.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(vals, vec![it_en(lang, "none", "nessuno"), "256M", "1G", "0"]);
    });
}

#[test]
fn req_141_net_detail() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let all = titles(&h, PanelId::Net);
        let rete = |n: &str| format!("{} {n}", it_en(lang, "Network", "Rete"));
        assert_eq!(
            all,
            vec![
                "↓ RX".to_string(),
                "↑ TX".to_string(),
                it_en(lang, "Network", "Rete").to_string(),
                rete("backend"),
                rete("proxy"),
                it_en(lang, "Ports", "Porte").to_string(),
                "DNS".to_string(),
            ]
        );
        let rx = section(&h, PanelId::Net, "↓ RX");
        assert_eq!(rx[0].1, "5K/s");
        assert_eq!(get(&rx, it_en(lang, "total", "totale")).map(|v| v.ends_with('M')), Some(true));
        let proxy = section(&h, PanelId::Net, &rete("proxy"));
        assert_eq!(proxy[0], ("IP".into(), "172.21.0.3/16".into()));
        assert_eq!(get(&proxy, "MAC"), Some("02:42:ac:15:00:03"));
        let ports = section(&h, PanelId::Net, it_en(lang, "Ports", "Porte"));
        assert_eq!(
            ports,
            vec![("80/tcp".into(), it_en(lang, "published on 0.0.0.0:8080", "pubblicata su 0.0.0.0:8080").into())]
        );
        let dns = section(&h, PanelId::Net, "DNS");
        assert_eq!(get(&dns, it_en(lang, "extra hosts", "host aggiunti")), Some("host.docker.internal:host-gateway"));
        // rete host senza indirizzi
        with_details(&mut h, |d| {
            d.networks = vec![ctop_core::model::NetworkDetail { name: "host".into(), ..Default::default() }]
        });
        assert_eq!(
            section(&h, PanelId::Net, &rete("host")),
            vec![("IP".into(), it_en(lang, "the host's", "quello dell'host").into())]
        );
        // nessuna porta
        let h = open_on(lang, "mosquitto", 2, false);
        let mut h2 = h;
        with_details(&mut h2, |_| {});
        let ports = section(&h2, PanelId::Net, it_en(lang, "Ports", "Porte"));
        assert_eq!(ports, vec![(it_en(lang, "ports", "porte").into(), it_en(lang, "none", "nessuna").into())]);
        // porta esposta
        let h3 = open_on(lang, "traefik", 2, false);
        let mut h3 = h3;
        with_details(&mut h3, |_| {});
        let ports = section(&h3, PanelId::Net, it_en(lang, "Ports", "Porte"));
        assert!(
            ports.contains(&("80/tcp".into(), it_en(lang, "exposed, not published", "esposta, non pubblicata").into()))
        );
    });
}

#[test]
fn req_142_io_detail_mounts() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let all = titles(&h, PanelId::Io);
        assert_eq!(&all[..2], [it_en(lang, "↓ read", "↓ lettura"), it_en(lang, "↑ write", "↑ scrittura")]);
        assert_eq!(&all[2..], ["/var/www/html", "/mnt/foto", "/mnt/backup"]);
        let html = section(&h, PanelId::Io, "/var/www/html");
        assert_eq!(html[1].1, "volume nextcloud_html");
        assert_eq!(html[2].1, it_en(lang, "read-write", "lettura e scrittura"));
        let foto = section(&h, PanelId::Io, "/mnt/foto");
        assert_eq!(foto[1].1, "bind");
        assert_eq!(foto[2].1, it_en(lang, "read-only, rslave", "sola lettura, rslave"));
        assert_eq!(section(&h, PanelId::Io, "/mnt/backup")[1].1, "volume nas_backup (rclone)");
        with_details(&mut h, |d| d.mounts.clear());
        let mounts = section(&h, PanelId::Io, it_en(lang, "Mounts", "Mount"));
        assert_eq!(mounts, vec![(it_en(lang, "mounts", "mount").into(), it_en(lang, "none", "nessuno").into())]);
    });
}

#[test]
fn req_143_period_rows_follow_the_data() {
    for_each_lang(|lang| {
        let usage = |n: u64| {
            let h = open_on(lang, "nextcloud-app", n, true);
            section(&h, PanelId::Mem, it_en(lang, "Usage", "Uso"))
                .into_iter()
                .skip(3)
                .map(|(k, _)| k)
                .collect::<Vec<_>>()
        };
        assert!(usage(0).is_empty(), "senza dati nessuna riga");
        assert_eq!(usage(42), vec![it_en(lang, "last 42s", "ultimi 42s")]);
        assert_eq!(
            usage(400),
            vec![
                it_en(lang, "last minute", "ultimo minuto"),
                it_en(lang, "last 5 minutes", "ultimi 5 minuti"),
                it_en(lang, "last 6m40s", "ultimi 6m40s"),
            ]
        );
        let h = open_on(lang, "nextcloud-app", 60, true);
        let rows = section(&h, PanelId::Mem, it_en(lang, "Usage", "Uso"));
        let stats = it_en(lang, "avg 630M · low 600M · peak 659M", "media 630M · min 600M · picco 659M");
        assert_eq!(rows[3], (it_en(lang, "last minute", "ultimo minuto").into(), stats.into()));
    });
}

#[test]
fn req_146_without_details_only_the_container_section_with_header_fields() {
    for_each_lang(|lang| {
        let h = open_on(lang, "grafana", 3, false);
        assert_eq!(titles(&h, PanelId::Container), vec!["Container".to_string()]);
        let rows = section(&h, PanelId::Container, "Container");
        let keys: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            match lang {
                Lang::It => vec![
                    "nome",
                    "immagine",
                    "stato",
                    "id",
                    "attivo da",
                    "creato",
                    "salute",
                    "riavvii",
                    "pid",
                    "IP",
                    "porte"
                ],
                _ => vec![
                    "name", "image", "state", "id", "uptime", "created", "health", "restarts", "pids", "IPs", "ports"
                ],
            }
        );
        assert_eq!(titles(&h, PanelId::Cpu), vec![it_en(lang, "Usage", "Uso").to_string()], "niente Limits");
        let mut h = h;
        h.keys(&[Key::Enter, Key::Enter]);
        assert_shows(&h.render(W, H), it_en(lang, "Container details (11)", "Dettagli Container (11)"));
    });
}
