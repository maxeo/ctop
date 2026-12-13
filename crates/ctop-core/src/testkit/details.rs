//! Un container di prova con variabili d'ambiente, etichette e dettagli completi, sul modello di
//! `nextcloud-app` del mockup (capitolo 6).

use super::fixtures::{ContainerBuilder, GIB, MIB};
use crate::model::{
    Container, ContainerDetails, Health, HealthCheck, Moment, MountDetail, MountKind, NetworkDetail, State, nanos_utc,
};

fn s(v: &str) -> String {
    v.to_string()
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(k, v)| (s(k), s(v))).collect()
}

/// `nextcloud-app`: in esecuzione, sano, con porte, due reti, segreti nelle variabili e nelle etichette.
pub fn nextcloud() -> Container {
    let mut c = ContainerBuilder::new("nextcloud-app", State::Running)
        .image("nextcloud:30-apache")
        .health(Health::Healthy)
        .cpu(24.0)
        .mem(612 * MIB, 2 * GIB)
        .net(120 * MIB, 40 * MIB)
        .io(300 * MIB, 90 * MIB)
        .pids(23)
        .uptime(Some(3 * 7 * 86_400 + 100))
        .created("Thu Nov 26 07:44:03")
        .published("0.0.0.0", 8080, 80, "tcp")
        .net_addr("backend", "172.20.0.5")
        .net_addr("proxy", "172.21.0.3")
        .build();
    c.env = pairs(&[
        ("PHP_MEMORY_LIMIT", "1G"),
        ("NC_APP_10", "richdocuments"),
        ("MYSQL_PASSWORD", "Nc-db-Rossi-2026"),
        ("DATABASE_URL", "mysql://nextcloud:Nc-db-Rossi-2026@mariadb:3306/nextcloud"),
        ("NC_APP_2", "contacts"),
        ("no_proxy", "localhost,127.0.0.1"),
        (
            "NEXTCLOUD_TRUSTED_DOMAINS",
            "cloud.casa-rossi.it nextcloud.homelab.lan 192.168.1.20 nextcloud-app foto.casa-rossi.it documenti.casa-rossi.it localhost",
        ),
        ("APACHE_BODY_LIMIT", "1073741824"),
        ("MYSQL_HOST", "mariadb"),
        ("OVERWRITEPROTOCOL", "https"),
        ("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"),
        ("REDIS_HOST", "redis-cache"),
        ("SMTP_HOST", "smtp.fastmail.com"),
        ("SMTP_PASSWORD", "fm-app-8k2p-q7zx"),
        ("SMTP_PORT", "587"),
        ("TZ", "Europe/Rome"),
    ]);
    c.labels = pairs(&[
        ("traefik.http.middlewares.nc-auth.basicauth.users", "admin:$apr1$x8Q2vR7k$Hf3pL0aZ9yWbN2cE4tQ1s/"),
        ("com.docker.compose.project", "nextcloud"),
        ("traefik.enable", "true"),
    ]);
    c
}

/// I dettagli di `nextcloud-app`, con gli istanti in UTC.
pub fn nextcloud_details() -> ContainerDetails {
    let at = |h, m, sec| Some(Moment::utc(nanos_utc(2026, 11, 26, h, m, sec, 0)));
    ContainerDetails {
        image_id: s("sha256:4f1c9e"),
        platform: s("linux"),
        created: at(7, 44, 3),
        hostname: s("nextcloud"),
        domainname: s("homelab.lan"),
        started: at(7, 44, 5),
        pid: Some(284_113),
        restart_policy: s("unless-stopped"),
        path: s("/entrypoint.sh"),
        args: vec![s("apache2-foreground")],
        entrypoint: vec![s("/entrypoint.sh")],
        cmd: vec![s("apache2-foreground")],
        working_dir: s("/var/www/html"),
        stop_signal: s("SIGWINCH"),
        health: Some(HealthCheck {
            test: vec![s("curl -fsS http://localhost/status.php || exit 1")],
            interval: s("30s"),
            timeout: s("10s"),
            retries: 3,
            failing_streak: 0,
            last_check: at(21, 13, 50),
            last_exit_code: Some(0),
            last_output: s("{\"installed\":true}"),
        }),
        cap_drop: vec![s("NET_RAW")],
        log_driver: s("json-file"),
        log_path: s("/var/lib/docker/containers/abc/abc-json.log"),
        log_opts: pairs(&[("max-size", "20m"), ("max-file", "5")]),
        nano_cpus: 2_000_000_000,
        pids_limit: 2048,
        memory: 2 * GIB as i64,
        memory_reservation: 0,
        memory_swap: -1,
        network_mode: s("backend"),
        networks: vec![
            NetworkDetail {
                name: s("proxy"),
                ip: s("172.21.0.3"),
                prefix: 16,
                gateway: s("172.21.0.1"),
                mac: s("02:42:ac:15:00:03"),
                aliases: vec![s("nextcloud-app")],
                ..Default::default()
            },
            NetworkDetail { name: s("backend"), ip: s("172.20.0.5"), prefix: 16, ..Default::default() },
        ],
        dns: vec![s("192.168.1.2")],
        extra_hosts: vec![s("host.docker.internal:host-gateway")],
        mounts: vec![
            MountDetail {
                destination: s("/var/www/html"),
                source: s("/var/lib/docker/volumes/nextcloud_html/_data"),
                kind: MountKind::Volume { name: s("nextcloud_html"), driver: s("local") },
                read_only: false,
                propagation: String::new(),
            },
            MountDetail {
                destination: s("/mnt/foto"),
                source: s("/mnt/nas/foto"),
                kind: MountKind::Bind,
                read_only: true,
                propagation: s("rslave"),
            },
            MountDetail {
                destination: s("/mnt/backup"),
                source: s("/var/lib/docker/plugins/rclone/nas_backup"),
                kind: MountKind::Volume { name: s("nas_backup"), driver: s("rclone") },
                read_only: false,
                propagation: String::new(),
            },
        ],
        ..Default::default()
    }
}
