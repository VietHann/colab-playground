//! One runtime: what it is, what it costs, when it stops, its forwards, and the actions it
//! allows. Stop works for every runtime on every account. Extend, cancelling auto-stop and
//! forwarding need the owning account to be active (the card offers to switch instead) and a
//! named runtime (runtimes opened elsewhere show them disabled with the reason).

use colab_playground_core::{
    backend::Runtime,
    guard::{Concern, Limit},
    tunnel::{TunnelInfo, TunnelState},
};
use ely_gpui_component::{
    buttons::{Button, ButtonVariant, CopyButton, IconButton},
    data_display::{Badge, Tone},
    feedback::{Alert, InlineMessage},
    layout::Card,
    primitives::{IconName, Severity, Tooltip},
    theme::{ActiveTheme, ControlSize, TextSize},
    typography::Caption,
};
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div,
};

use crate::{
    errors, format,
    i18n::{keys, tr, tr_args},
    state::{AppState, Op, key_of, local_url, runtime_label},
    ui::{
        parts::{captioned, figure},
        tagged,
    },
};

/// Selector around a runtime's card: `runtime <label>`.
pub fn runtime_selector(label: &str) -> String {
    format!("runtime {label}")
}
pub fn stop_selector(label: &str) -> String {
    format!("runtime-stop {label}")
}
pub fn extend_selector(label: &str) -> String {
    format!("runtime-extend {label}")
}
pub fn forward_selector(label: &str) -> String {
    format!("runtime-forward {label}")
}
pub fn cancel_auto_stop_selector(label: &str) -> String {
    format!("runtime-cancel-auto-stop {label}")
}
pub fn set_auto_stop_selector(label: &str) -> String {
    format!("runtime-set-auto-stop {label}")
}
pub fn switch_selector(label: &str) -> String {
    format!("runtime-switch {label}")
}

fn stat(label: SharedString, value: SharedString, cx: &App) -> impl IntoElement {
    captioned(label, figure(value, TextSize::Base, cx))
        .flex_1()
        .min_w(cx.theme().label_width())
        .gap_0p5()
}

pub(super) fn render(
    runtime: &Runtime,
    state: &AppState,
    handle: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let label = runtime_label(runtime);
    // Element ids come from this, not the label: two runtimes can share a label (the same
    // name on two accounts, or no name and the same hardware).
    let key = key_of(&runtime.id);
    let now = state.sessions_now();
    let unknown = || tr(cx, keys::SUMMARY_UNKNOWN);
    let tracked = runtime.tracked.as_ref();
    let hardware = tracked
        .and_then(|t| format::hardware(cx, t.gpu.as_deref(), t.vram_mib))
        .unwrap_or_else(|| runtime.hardware.clone().into());
    let location = runtime
        .region
        .as_deref()
        .map_or_else(unknown, |r| format::location(cx, r));
    let started = tracked.map(|t| t.spend.started_at).or_else(|| {
        runtime
            .cli_session
            .as_ref()
            .and_then(|session| session.created_at)
    });
    let uptime = match (started, now) {
        (Some(started), Some(now)) => {
            format::duration(cx, now.duration_since(started).unwrap_or_default())
        }
        _ => unknown(),
    };
    let rate = runtime
        .estimated_rate_cu_per_hour
        .map_or_else(unknown, |r| format::approx(cx, &format::cu_rate(cx, r)));
    let spend = runtime
        .estimated_spend_cu
        .map_or_else(unknown, |s| format::approx(cx, &format::cu(cx, s)));
    let auto_stop = match (runtime.auto_stop_at, now) {
        (Some(at), Some(now)) => tr_args(
            cx,
            keys::RUNTIME_AUTO_STOP_IN,
            &[(
                "time",
                &format::duration(cx, at.duration_since(now).unwrap_or_default()),
            )],
        ),
        (Some(_), None) => unknown(),
        (None, _) if runtime.managed => tr(cx, keys::RUNTIME_AUTO_STOP_OFF),
        (None, _) => tr(cx, keys::RUNTIME_AUTO_STOP_NONE),
    };
    let stopping = state.is_stopping(&runtime.id);
    let mut badges = div().flex().flex_wrap().gap_1p5();
    if !runtime.managed {
        badges = badges.child(Badge::new(tr(cx, keys::RUNTIME_UNMANAGED)).tone(Tone::Warning));
    }
    if runtime.high_mem {
        badges = badges.child(Badge::new(tr(cx, keys::RUNTIME_HIGH_MEM)));
    }
    if tracked.is_some_and(|t| t.drive_connected_at.is_some()) {
        badges = badges.child(tagged(
            format!("runtime-drive {label}"),
            div()
                .id(SharedString::from(format!("drive-{key}")))
                .tooltip(Tooltip::text(tr(cx, keys::RUNTIME_DRIVE_HINT)))
                .child(Badge::new(tr(cx, keys::RUNTIME_DRIVE)).tone(Tone::Info)),
        ));
    }
    if stopping {
        badges = badges.child(Badge::new(tr(cx, keys::RUNTIME_STOPPING)).tone(Tone::Info));
    }
    let header = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_size(theme.text_size(TextSize::Lg))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label.clone()),
        )
        .child(badges);
    let stats = div()
        .flex()
        .flex_wrap()
        .gap_4()
        .child(stat(tr(cx, keys::RUNTIME_HARDWARE), hardware, cx))
        .child(stat(tr(cx, keys::RUNTIME_LOCATION), location, cx))
        .child(stat(tr(cx, keys::RUNTIME_UPTIME), uptime, cx))
        .child(stat(tr(cx, keys::RUNTIME_RATE), rate, cx))
        .child(stat(tr(cx, keys::RUNTIME_SPEND), spend, cx))
        .child(stat(tr(cx, keys::RUNTIME_AUTO_STOP), auto_stop, cx));
    let mut card = Card::new().child(header).child(stats);
    if runtime.on_active_account && runtime.id.name.is_some() {
        card = card.child(resources(runtime, state, handle, cx));
    }
    if !runtime.managed {
        card = card.child(Caption::new(tr(cx, keys::RUNTIME_UNMANAGED_HINT)));
    }
    let armed = tracked
        .and_then(|t| t.watchdog.as_ref())
        .and_then(|w| w.enforced_deadline())
        .is_some();
    if runtime.auto_stop_at.is_some() && !armed {
        // The time comes from the app-side limit alone; the quit prompt says the same.
        card = card.child(tagged(
            format!("auto-stop-app-only {label}"),
            InlineMessage::new(Severity::Warning, tr(cx, keys::RUNTIME_AUTO_STOP_APP_ONLY)),
        ));
    }
    if let Some(error) = state.guard_stop_failure(&runtime.id) {
        let retry = handle.clone();
        let target = runtime.id.clone();
        card = card.child(tagged(
            format!("guard-stop-failed {label}"),
            Alert::new(
                SharedString::from(format!("guard-stop-failed-{key}")),
                Severity::Danger,
                tr(cx, keys::GUARD_STILL_BILLING),
            )
            .body(errors::explain(error, false, cx).message)
            .action(
                Button::new(
                    SharedString::from(format!("guard-retry-{key}")),
                    tr(cx, keys::STOP_ACTION),
                )
                .size(ControlSize::Sm)
                .on_click(move |_, _, cx| {
                    retry.update(cx, |state, cx| state.request_stop(target.clone(), cx))
                }),
            ),
        ));
    }
    let warnings = state.guard_warnings(&runtime.id);
    if !warnings.is_empty() {
        let near_auto_stop = warnings.iter().any(|c| {
            matches!(
                c,
                Concern::Limit {
                    limit: Limit::Runtime,
                    ..
                }
            )
        });
        let unknown_only = warnings
            .iter()
            .all(|c| matches!(c, Concern::UsageUnknown { .. }));
        let mut message = div().flex().flex_col().gap_1().child(InlineMessage::new(
            if unknown_only {
                Severity::Info
            } else {
                Severity::Warning
            },
            tr_args(
                cx,
                keys::GUARD_WARN_LINE,
                &[("what", &format::concerns(cx, warnings))],
            ),
        ));
        if near_auto_stop
            && runtime.on_active_account
            && let Some(by) = state.rearm_duration()
        {
            let extend = handle.clone();
            let target = runtime.id.clone();
            message = message.child(
                div().child(
                    Button::new(
                        SharedString::from(format!("guard-extend-{key}")),
                        tr_args(
                            cx,
                            keys::RUNTIME_EXTEND_BY,
                            &[("time", &format::duration(cx, by))],
                        ),
                    )
                    .size(ControlSize::Sm)
                    .on_click(move |_, _, cx| {
                        extend.update(cx, |state, cx| state.extend_session(target.clone(), cx))
                    }),
                ),
            );
        }
        card = card.child(tagged(format!("guard-warning {label}"), message));
    }
    let tunnels = state.tunnels_for(&runtime.id);
    if !tunnels.is_empty() {
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(Caption::new(tr(cx, keys::RUNTIME_FORWARDS)))
                .children(
                    tunnels
                        .into_iter()
                        .map(|tunnel| forward_row(tunnel, handle, cx)),
                ),
        );
    }
    card = card.child(actions(runtime, &label, stopping, state, handle, cx));
    tagged(runtime_selector(&label), card)
        .w_full()
        .into_any_element()
}

fn resources(
    runtime: &Runtime,
    state: &AppState,
    handle: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let target = runtime.id.clone();
    let key = key_of(&target);
    let refresh = handle.clone();
    let button = Button::new(
        SharedString::from(format!("resources-{key}")),
        tr(cx, keys::RESOURCE_REFRESH),
    )
    .size(ControlSize::Sm)
    .disabled(state.is_busy(Op::Resources) || state.is_stopping(&target))
    .on_click(move |_, _, cx| {
        refresh.update(cx, |state, cx| state.refresh_resources(target.clone(), cx))
    });
    let watch = handle.clone();
    let watch_target = runtime.id.clone();
    let watching = state.watching_resources(&runtime.id);
    let toggle = Button::new(
        SharedString::from(format!("resource-watch-{key}")),
        tr(cx, if watching { keys::RESOURCE_WATCH_OFF } else { keys::RESOURCE_WATCH_ON }),
    )
    .size(ControlSize::Sm)
    .on_click(move |_, _, cx| {
        watch.update(cx, |state, cx| state.toggle_resource_watch(watch_target.clone(), cx))
    });
    let mut panel = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().flex_wrap().gap_2()
            .child(tagged(format!("runtime-resources {}", runtime_label(runtime)), button))
            .child(toggle))
        .child(Caption::new(tr(cx, keys::RESOURCE_WATCH_NOTE)));
    if let Some((at, sample)) = state.resource_sample(&runtime.id) {
        let export = handle.clone();
        let export_target = runtime.id.clone();
        panel = panel.child(Button::new(
            SharedString::from(format!("export-monitor-{key}")),
            tr(cx, keys::MONITOR_EXPORT),
        )
        .size(ControlSize::Sm)
        .disabled(state.is_busy(Op::ExportMonitor) || state.store().dir().is_none())
        .on_click(move |_, _, cx| export.update(cx, |state, cx| state.export_monitor(export_target.clone(), cx))));
        panel = panel.child(Caption::new(tr(cx, keys::MONITOR_EXPORT_NOTE)));
        let unknown = || tr(cx, keys::SUMMARY_UNKNOWN);
        let percent = |p: Option<f64>| -> SharedString {
            p.map_or_else(unknown, |v| format!("{}%", format::number(cx, v, 1)).into())
        };
        let memory = |m: Option<&colab_playground_core::metrics::Memory>| -> SharedString {
            m.map_or_else(unknown, |m| {
                format!(
                    "{} / {} GiB",
                    format::number(cx, m.used_mib as f64 / 1024.0, 1),
                    format::number(cx, m.total_mib as f64 / 1024.0, 1)
                )
                .into()
            })
        };
        let age = state
            .sessions_now()
            .map_or_else(unknown, |now| format::age(cx, *at, now));
        panel = panel
            .child(Caption::new(tr_args(cx, keys::RESOURCE_SAMPLE, &[("age", &age)])))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(stat("CPU".into(), percent(sample.cpu_percent), cx))
                    .child(stat("RAM".into(), memory(sample.ram.as_ref()), cx))
                    .child(stat(tr(cx, keys::RESOURCE_DISK), memory(sample.disk.as_ref()), cx)),
            );
        for gpu in &sample.gpus {
            let temp = gpu.temperature.map_or_else(unknown, |v| {
                format!("{} °C", format::number(cx, v, 0)).into()
            });
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(stat(gpu.name.clone().into(), percent(gpu.utilization), cx))
                    .child(stat("VRAM".into(), memory(gpu.memory.as_ref()), cx))
                    .child(stat(tr(cx, keys::RESOURCE_TEMP), temp, cx)),
            );
        }
        if sample.gpus.is_empty() {
            panel = panel.child(Caption::new(tr(cx, keys::RESOURCE_GPU_UNKNOWN)));
        }
        if sample.training_jobs.is_empty() {
            if let Some(training) = &sample.training {
                panel = panel.child(training_panel(training, state.training_history(&runtime.id, &training.job), key, cx));
            }
        } else {
            for training in &sample.training_jobs {
                let job_key = key_of(&(key, &training.job));
                panel = panel.child(training_panel(training, state.training_history(&runtime.id, &training.job), job_key, cx));
            }
        }
        if let Some(history) = state.resource_history(&runtime.id).filter(|h| h.len() > 1) {
            let theme = cx.theme();
            let rows = [("CPU", false), ("GPU (max)", true)].into_iter().map(|(label, gpu)| {
                div().flex().flex_col().gap_1()
                    .child(Caption::new(label))
                    .child(div().flex().items_end().gap_0p5().children(history.iter().map(|(cpu, peak)| {
                        let value = if gpu { *peak } else { *cpu };
                        crate::ui::metrics::monitor_mark(
                            crate::ui::metrics::monitor_chart_height(value.unwrap_or(0.0) / 100.0),
                            if value.is_some() { theme.colors.accent } else { theme.colors.fg_subtle },
                        )
                    })))
            });
            panel = panel.child(Caption::new(tr(cx, keys::RESOURCE_HISTORY))).children(rows);
        }
    }
    panel.into_any_element()
}

fn training_panel(
    training: &colab_playground_core::metrics::TrainingSnapshot,
    history: Option<&colab_playground_core::metrics::TrainingHistory>,
    key: u64,
    cx: &App,
) -> AnyElement {
    let unknown = || tr(cx, keys::SUMMARY_UNKNOWN);
    let numeric = |n: Option<f64>| -> SharedString {
        n.map_or_else(unknown, |v| format!("{v:.6}").into())
    };
    let epoch: SharedString = match (training.epoch, training.epochs) {
        (Some(e), Some(n)) => format!("{e}/{n}").into(),
        (Some(e), None) => e.to_string().into(),
        _ => unknown(),
    };
    let state_key = match training.state.as_str() {
        "running" => keys::TRAIN_RUNNING,
        "completed" => keys::TRAIN_COMPLETED,
        "failed" => keys::TRAIN_FAILED,
        _ => keys::TRAIN_PAUSED,
    };
    let mut panel = div().flex().flex_col().gap_2()
        .child(Caption::new(tr(cx, keys::TRAIN_TITLE)))
        .child(format!("{} · {}", training.job, tr(cx, state_key)))
        .child(Caption::new(tr(cx, keys::TRAIN_REPORTED)))
        .child(format!("Unix: {}", training.reported_at))
        .child(div().flex().flex_wrap().gap_4()
            .child(stat("Epoch".into(), epoch, cx))
            .child(stat("Loss".into(), numeric(training.loss), cx))
            .child(stat("Val loss".into(), numeric(training.val_loss), cx))
            .child(stat("Learning rate".into(), numeric(training.learning_rate), cx)));
    if let (Some(epoch), Some(total)) = (training.epoch, training.epochs) {
        if total > 0 {
            let fraction = (f64::from(epoch) / f64::from(total)).clamp(0.0, 1.0);
            let colors = &cx.theme().colors;
            panel = panel
                .child(Caption::new(format!("{:.1}%", fraction * 100.0)))
                .child(div().flex().gap_0p5().children((0..20).map(|index| {
                    let active = f64::from(index + 1) / 20.0 <= fraction;
                    crate::ui::metrics::monitor_mark(
                        crate::ui::metrics::monitor_bar_height(),
                        if active { colors.success } else { colors.fg_subtle },
                    )
                })));
        }
    }
    if let Some(history) = history {
        let average = history.seconds_per_epoch()
            .filter(|seconds| *seconds <= 31_536_000.0)
            .map(|seconds| format::duration(cx, std::time::Duration::from_secs_f64(seconds)))
            .unwrap_or_else(unknown);
        let eta = history.remaining(training)
            .map(|duration| format::duration(cx, duration))
            .unwrap_or_else(unknown);
        panel = panel.child(div().flex().flex_wrap().gap_4()
            .child(stat(tr(cx, keys::TRAIN_EPOCH_TIME), average, cx))
            .child(stat(tr(cx, keys::TRAIN_ETA), eta, cx)));
        if history.points().len() > 1 {
            let colors = &cx.theme().colors;
            // Separate scales for loss/validation loss, including negative values.
            for (label, validation) in [("Loss", false), ("Val loss", true)] {
                let values: Vec<_> = history.points().iter().map(|point| {
                    if validation { point.val_loss } else { point.loss }
                }).collect();
                let min = values.iter().flatten().copied().reduce(f64::min);
                let max = values.iter().flatten().copied().reduce(f64::max);
                if let (Some(min), Some(max)) = (min, max) {
                    let span = max - min;
                    panel = panel.child(Caption::new(format!("{label} · {min:.4} – {max:.4}")))
                        .child(div().flex().items_end().gap_0p5().children(values.into_iter().map(|value| {
                            let ratio = value.map(|v| if span.is_finite() && span > 0.0 {
                                (v - min) / span
                            } else { 0.5 });
                            crate::ui::metrics::monitor_mark(
                                crate::ui::metrics::monitor_chart_height(ratio.unwrap_or(0.0)),
                                if ratio.is_some() { colors.accent } else { colors.fg_subtle },
                            )
                        })));
                }
            }
            panel = panel.child(Caption::new(tr(cx, keys::TRAIN_HISTORY_NOTE)));
        }
    }
    if let Some(path) = &training.checkpoint {
        panel = panel
            .child(Caption::new(tr(cx, keys::TRAIN_CHECKPOINT)))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().min_w_0().child(path.clone()))
                .child(CopyButton::new(
                    SharedString::from(format!("copy-checkpoint-{key}")),
                    path.clone(),
                )));
    }
    panel.into_any_element()
}

fn actions(
    runtime: &Runtime,
    label: &str,
    stopping: bool,
    state: &AppState,
    handle: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let target = runtime.id.clone();
    let key = key_of(&target);
    let stop = {
        let (handle, target) = (handle.clone(), target.clone());
        tagged(
            stop_selector(label),
            Button::new(
                SharedString::from(format!("stop-{key}")),
                tr(cx, keys::STOP_ACTION),
            )
            .variant(ButtonVariant::Danger)
            .icon(IconName::Square)
            .size(ControlSize::Sm)
            .loading(stopping)
            .disabled(stopping)
            .on_click(move |_, _, cx| {
                handle.update(cx, |state, cx| state.request_stop(target.clone(), cx))
            }),
        )
    };
    let mut row = div().flex().flex_wrap().items_center().gap_2().child(stop);
    if !runtime.on_active_account {
        let (handle, account) = (handle.clone(), runtime.id.account.clone());
        return row
            .child(tagged(
                switch_selector(label),
                Button::new(
                    SharedString::from(format!("switch-{key}")),
                    tr(cx, keys::RUNTIME_SWITCH),
                )
                .size(ControlSize::Sm)
                .icon(IconName::Link)
                .on_click(move |_, _, cx| {
                    handle.update(cx, |state, cx| state.request_switch(account.clone(), cx))
                }),
            ))
            .child(Caption::new(tr(cx, keys::RUNTIME_SWITCH_HINT)))
            .into_any_element();
    }
    let named = runtime.id.name.is_some();
    if named && runtime.managed {
        let tools = handle.clone();
        let selected = target.clone();
        row = row.child(Button::new(
            SharedString::from(format!("runtime-tools-{key}")),
            tr(cx, keys::TOOLS_QUICK_OPEN),
        )
        .size(ControlSize::Sm)
        .disabled(stopping || state.is_busy(Op::RunTemplate))
        .on_click(move |_, _, cx| tools.update(cx, |state, cx| state.open_runtime_tools(selected.clone(), cx))));
    }
    // Actions that cannot apply are left out; only forwarding stays visible (disabled, with
    // the reason) on runtimes this app cannot address by name.
    if named && runtime.auto_stop_at.is_some() {
        if let Some(by) = state.rearm_duration() {
            let (handle, target) = (handle.clone(), target.clone());
            let busy = state.is_busy(Op::Extend(key_of(&target)));
            row = row.child(tagged(
                extend_selector(label),
                Button::new(
                    SharedString::from(format!("extend-{key}")),
                    tr_args(
                        cx,
                        keys::RUNTIME_EXTEND_BY,
                        &[("time", &format::duration(cx, by))],
                    ),
                )
                .size(ControlSize::Sm)
                .loading(busy)
                .on_click(move |_, _, cx| {
                    handle.update(cx, |state, cx| state.extend_session(target.clone(), cx))
                }),
            ));
        }
        let (handle, target) = (handle.clone(), target.clone());
        row = row.child(tagged(
            cancel_auto_stop_selector(label),
            Button::new(
                SharedString::from(format!("cancel-auto-stop-{key}")),
                tr(cx, keys::RUNTIME_CANCEL_AUTO_STOP),
            )
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .on_click(move |_, _, cx| {
                handle.update(cx, |state, cx| {
                    state.request_cancel_auto_stop(target.clone(), cx)
                })
            }),
        ));
    } else if named
        && runtime.managed
        && let Some(by) = state.rearm_duration()
    {
        let (handle, target) = (handle.clone(), target.clone());
        let busy = state.is_busy(Op::Extend(key_of(&target)));
        row = row.child(tagged(
            set_auto_stop_selector(label),
            Button::new(
                SharedString::from(format!("set-auto-stop-{key}")),
                tr_args(
                    cx,
                    keys::RUNTIME_SET_AUTO_STOP,
                    &[("time", &format::duration(cx, by))],
                ),
            )
            .size(ControlSize::Sm)
            .loading(busy)
            .on_click(move |_, _, cx| {
                handle.update(cx, |state, cx| state.set_auto_stop(target.clone(), cx))
            }),
        ));
    }
    let (forward_handle, forward_target) = (handle.clone(), target.clone());
    let forward = Button::new(
        SharedString::from(format!("forward-{key}")),
        tr(cx, keys::FORWARD_TITLE),
    )
    .variant(ButtonVariant::Ghost)
    .icon(IconName::Link)
    .size(ControlSize::Sm)
    .on_click(move |_, _, cx| {
        forward_handle.update(cx, |state, cx| {
            state.open_forward_dialog(forward_target.clone(), cx)
        })
    });
    let forward: AnyElement = if named {
        forward.into_any_element()
    } else {
        div()
            .id(SharedString::from(format!("forward-wrap-{key}")))
            .tooltip(Tooltip::text(tr(cx, keys::RUNTIME_UNNAMED_REASON)))
            .child(forward.disabled(true))
            .into_any_element()
    };
    row.child(tagged(forward_selector(label), forward))
        .into_any_element()
}

/// One forward: state, address (copy, open) and close.
pub fn forward_row(tunnel: &TunnelInfo, handle: &Entity<AppState>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let ssh = tunnel.spec.remote_port == 22;
    let url = if ssh {
        format!("127.0.0.1:{}", tunnel.spec.local_port)
    } else {
        local_url(&tunnel.spec)
    };
    let (text, tone) = match &tunnel.state {
        TunnelState::Starting => (tr(cx, keys::TUNNEL_STARTING), Tone::Info),
        TunnelState::Up => match tunnel.healthy {
            Some(false) => (tr(cx, keys::TUNNEL_UP_UNHEALTHY), Tone::Warning),
            _ => (tr(cx, keys::TUNNEL_UP), Tone::Success),
        },
        TunnelState::Reconnecting { attempt, .. } => (
            tr_args(
                cx,
                keys::TUNNEL_RECONNECTING,
                &[("n", &attempt.to_string())],
            ),
            Tone::Warning,
        ),
        TunnelState::Failed { .. } => (tr(cx, keys::TUNNEL_FAILED), Tone::Danger),
        TunnelState::Stopped => (tr(cx, keys::TUNNEL_STOPPED), Tone::Neutral),
    };
    let id = tunnel.id;
    let close = handle.clone();
    let open_url = url.clone();
    let terminal = tunnel.state.is_terminal();
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .text_size(theme.text_size(TextSize::Sm))
        .child(Badge::new(text).tone(tone))
        .child(
            div()
                .font_family(theme.mono_family.clone())
                .child(format!("{url} → {}", tunnel.spec.remote_port)),
        );
    if ssh && matches!(&tunnel.state, TunnelState::Up) {
        let port = tunnel.spec.local_port;
        let alias = format!("colab-local-{port}");
        let config = format!(
            "Host {alias}\n    HostName 127.0.0.1\n    Port {port}\n    User root\n    HostKeyAlias {alias}\n"
        );
        let launchers = [
            ("terminal", keys::TOOLS_OPEN_TERMINAL),
            ("files", keys::TOOLS_OPEN_FILES),
            ("vscode", keys::TOOLS_OPEN_VSCODE),
        ];
        let native = cfg!(target_os = "linux");
        let tools = launchers.into_iter().map(|(tool, label)| {
            let open = handle.clone();
            Button::new(SharedString::from(format!("launch-{tool}-{}", id.0)), tr(cx, label))
                .size(ControlSize::Sm)
                .on_click(move |_, _, cx| open.update(cx, |state, cx| state.launch_ssh_tool(id, tool, cx)))
        });
        row = row.child(
            div().flex().flex_col().gap_1()
                .child(Caption::new(tr(cx, keys::TOOLS_SSH_NOTE)))
                .children(native.then(|| div().flex().flex_wrap().gap_2().children(tools)))
                .child(div().flex().flex_wrap().gap_2().items_center()
                    .child(Caption::new("SSH"))
                    .child(CopyButton::new(
                        SharedString::from(format!("copy-ssh-{}", id.0)),
                        format!("ssh -p {port} root@127.0.0.1"),
                    ))
                    .child(Caption::new("SFTP"))
                    .child(CopyButton::new(
                        SharedString::from(format!("copy-sftp-{}", id.0)),
                        format!("sftp -P {port} root@127.0.0.1"),
                    ))
                    .child(Caption::new("VS Code · SSH config"))
                    .child(CopyButton::new(
                        SharedString::from(format!("copy-vscode-config-{}", id.0)),
                        config,
                    ))
                    .child(Caption::new("VS Code · CLI"))
                    .child(CopyButton::new(
                        SharedString::from(format!("copy-vscode-{}", id.0)),
                        format!("code --remote ssh-remote+{alias} /content"),
                    ))),
        );
    } else if !terminal && !ssh {
        row = row
            .child(CopyButton::new(
                SharedString::from(format!("copy-tunnel-{}", id.0)),
                url.clone(),
            ))
            .child(
                IconButton::new(
                    SharedString::from(format!("open-tunnel-{}", id.0)),
                    IconName::ExternalLink,
                )
                .tooltip(tr(cx, keys::ACTION_OPEN_BROWSER))
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, cx| cx.open_url(&open_url)),
            );
    }
    if let TunnelState::Failed { error } = &tunnel.state {
        row = row.child(Caption::new(errors::explain(error, false, cx).message));
    }
    row.child(tagged(
        format!("tunnel-close {}", tunnel.spec.local_port),
        IconButton::new(
            SharedString::from(format!("close-tunnel-{}", id.0)),
            IconName::X,
        )
        .tooltip(tr(
            cx,
            if terminal {
                keys::ACTION_DISMISS
            } else {
                keys::FORWARD_CLOSE
            },
        ))
        .variant(ButtonVariant::Ghost)
        .on_click(move |_, _, cx| {
            close.update(cx, |state, cx| {
                if terminal {
                    state.dismiss_forward(id, cx)
                } else {
                    state.close_forward(id, cx)
                }
            })
        }),
    ))
    .into_any_element()
}
