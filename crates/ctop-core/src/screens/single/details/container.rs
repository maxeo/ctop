//! Il dettaglio `Container` (REQ-138) e, con un connettore senza dettagli, la sola sezione `Container` con i
//! campi dell'intestazione (REQ-146).

use super::{quote_args, rows, section};
use crate::i18n::{Lang, Text, tr};
use crate::model::{Container, ContainerDetails, State};
use crate::redact::redact;
use crate::screens::single::draw::{HEADER_FIELDS, header_value, state_text};
use crate::screens::single::kvlist::Section;
use crate::t;

/// Restart policy senza nome: il nome di Docker, che non si traduce (REQ-138).
const NO_POLICY: &str = "no";

fn yes(lang: Lang, on: bool) -> String {
    if on { tr(lang, Text::ValYes, &[]) } else { String::new() }
}

/// La sola sezione `Container` con name, image, state e i campi dell'intestazione (REQ-146).
pub fn without_details(lang: Lang, c: &Container) -> Vec<Section> {
    let mut r = vec![
        (Text::RowName, c.name.clone()),
        (Text::RowImage, c.image.clone()),
        (Text::RowState, state_text(c).to_string()),
    ];
    r.extend(HEADER_FIELDS.iter().map(|f| (*f, header_value(lang, c, *f))));
    section(lang, Text::SvPanelContainer, rows(lang, &r)).into_iter().collect()
}

/// Le sezioni del dettaglio `Container` (REQ-138).
pub fn sections(lang: Lang, c: &Container, d: &ContainerDetails) -> Vec<Section> {
    let moment = |m: &Option<crate::model::Moment>| m.as_ref().map_or_else(String::new, |m| m.local.clone());
    let hostname =
        if d.domainname.is_empty() { d.hostname.clone() } else { format!("{}.{}", d.hostname, d.domainname) };
    let general = rows(
        lang,
        &[
            (Text::RowName, c.name.clone()),
            (Text::SvFieldId, c.id.clone()),
            (Text::RowImage, c.image.clone()),
            (Text::RowImageId, d.image_id.clone()),
            (Text::RowPlatform, d.platform.clone()),
            (Text::SvFieldCreated, moment(&d.created)),
            (Text::RowHostname, hostname),
        ],
    );

    let alive = matches!(c.state, State::Running | State::Paused);
    let mut st = vec![(Text::RowStatus, state_text(c).to_string()), (Text::RowStarted, moment(&d.started))];
    if !alive {
        st.push((Text::RowFinished, moment(&d.finished)));
        st.push((Text::RowExitCode, d.exit_code.map_or_else(String::new, |e| e.to_string())));
    }
    if alive {
        st.push((Text::RowPidOnHost, d.pid.filter(|p| *p > 0).map_or_else(String::new, |p| p.to_string())));
    }
    st.push((Text::RowOomKilled, yes(lang, d.oom_killed)));
    st.push((Text::RowError, d.error.clone()));
    let policy = if d.restart_policy.is_empty() { NO_POLICY } else { &d.restart_policy };
    let policy = if d.restart_max > 0 {
        t!(lang, ValMaxRetries, policy = policy, n = d.restart_max)
    } else {
        policy.to_string()
    };
    st.push((Text::RowRestartPolicy, policy));
    st.push((Text::SvFieldRestarts, c.restarts.map_or_else(String::new, |r| r.to_string())));

    let mut full = vec![d.path.clone()];
    full.extend(d.args.iter().cloned());
    let command = quote_args(&full);
    let cmd = quote_args(&d.cmd);
    let process = rows(
        lang,
        &[
            (Text::RowCommand, command.clone()),
            (Text::RowEntrypoint, quote_args(&d.entrypoint)),
            (Text::RowCmd, if cmd == command { String::new() } else { cmd }),
            (Text::RowWorkingDir, d.working_dir.clone()),
            (Text::RowUser, d.user.clone()),
            (Text::RowStopSignal, d.stop_signal.clone()),
            (Text::RowTty, yes(lang, d.tty)),
            (Text::RowInit, yes(lang, d.init)),
        ],
    );

    let security = rows(
        lang,
        &[
            (Text::RowPrivileged, yes(lang, d.privileged)),
            (Text::RowReadOnlyRootfs, yes(lang, d.readonly_rootfs)),
            (Text::RowCapAdd, d.cap_add.join(", ")),
            (Text::RowCapDrop, d.cap_drop.join(", ")),
        ],
    );
    let mut logging = rows(lang, &[(Text::RowDriver, d.log_driver.clone()), (Text::RowPath, d.log_path.clone())]);
    let mut opts = d.log_opts.clone();
    opts.sort();
    logging.extend(opts.into_iter().filter(|(_, v)| !v.trim().is_empty()));
    let mut labels: Vec<(String, String)> = c.labels.iter().map(|(k, v)| (k.clone(), redact(k, v))).collect();
    labels.sort();
    labels.retain(|(_, v)| !v.trim().is_empty());

    [
        section(lang, Text::SvPanelContainer, general),
        section(lang, Text::SecState, rows(lang, &st)),
        section(lang, Text::SecProcess, process),
        section(lang, Text::SecHealth, health_rows(lang, c, d)),
        section(lang, Text::SecSecurity, security),
        section(lang, Text::SecLogging, logging),
        section(lang, Text::SecLabels, labels),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// La sezione `Health`: senza controllo di salute la sola riga `status` = `N/A (no healthcheck)`.
fn health_rows(lang: Lang, c: &Container, d: &ContainerDetails) -> Vec<(String, String)> {
    let Some(h) = d.health.as_ref() else {
        return rows(lang, &[(Text::RowStatus, tr(lang, Text::ValNoHealthcheck, &[]))]);
    };
    let positive = |n: u32| if n > 0 { n.to_string() } else { String::new() };
    rows(
        lang,
        &[
            (Text::RowStatus, c.health.map_or_else(String::new, |h| h.as_str().to_string())),
            (Text::RowCheck, quote_args(&h.test)),
            (Text::RowInterval, h.interval.clone()),
            (Text::RowTimeout, h.timeout.clone()),
            (Text::RowRetries, positive(h.retries)),
            (Text::RowFailingStreak, positive(h.failing_streak)),
            (Text::RowLastCheck, h.last_check.as_ref().map_or_else(String::new, |m| m.local.clone())),
            (Text::RowLastExitCode, h.last_exit_code.map_or_else(String::new, |e| e.to_string())),
            (Text::RowLastOutput, h.last_output.clone()),
        ],
    )
}
