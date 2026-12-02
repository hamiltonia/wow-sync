//! The pages: Overview, History, Computers, Settings, About, and the first-run setup form.

use crate::app::{now_ms, Act, Bk, SetupAct, Shell};
use crate::model::{self, Page};
use crate::theme::{ThemeChoice, Tone};
use crate::ui::u;
use gpui::accesskit::Role;
use gpui::{div, prelude::*, rgb, AnyElement, Context, Div, FontWeight, SharedString};
use std::collections::BTreeMap;
use wow_sync_snap::{
    Activity, ComputerRow, GroupChoice, HistoryEntry, Keep, Prompt, UnsavedChoice, VariantStatus,
};

impl Shell {
    pub fn page_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        match self.page {
            Page::Overview => self.overview_view(cx),
            Page::History => self.history_view(cx),
            Page::Computers => self.computers_view(cx),
            Page::Log => self.log_view(cx),
            Page::Settings => self.settings_view(cx),
            Page::About => self.about_view(cx),
        }
    }

    pub fn card(&self) -> Div {
        let pal = self.pal();
        div()
            .p(u(16.))
            .rounded(u(8.))
            .bg(rgb(pal.surface))
            .border_1()
            .border_color(rgb(pal.divider))
            .flex()
            .flex_col()
            .gap(u(8.))
    }

    pub fn title(&self, t: &str) -> Div {
        div()
            .text_size(u(17.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(SharedString::from(t.to_string()))
    }

    fn page_title(&self, t: &str) -> Div {
        div()
            .text_size(u(22.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(SharedString::from(t.to_string()))
    }

    // ---- Overview ----

    fn overview_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let now = now_ms();
        let mut col = div()
            .flex()
            .flex_col()
            .gap(u(14.))
            .child(self.page_title("Overview"));
        if self.status.removed_from_group {
            let c = self
                .card()
                .child(self.title("This computer was removed from its group"))
                .child(self.muted("It keeps its own files and no longer takes part. Set it up again from Settings to join a group."));
            col = col.child(c);
        }
        let vs = self.status.variants.clone();
        if vs.is_empty() {
            col = col.child(self.muted("No game version is set up on this computer."));
        }
        for (i, v) in vs.iter().enumerate() {
            let c = self.variant_card(i, v, now, cx);
            col = col.child(c);
        }
        col.into_any_element()
    }

    fn variant_card(
        &mut self,
        i: usize,
        v: &VariantStatus,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = self.pal();
        let h = model::headline(v, self.progress.as_ref());
        let working = v.activity != Activity::Idle;
        let saving_here = self.saving.as_deref() == Some(v.variant.as_str());
        let busy = self.busy();
        let mut card = self
            .card()
            .id(SharedString::from(format!("variant-{i}")))
            .role(Role::Group)
            .aria_label(SharedString::from(format!("{}: {}", v.label, h.text)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(10.))
                    .child(self.title(&v.label))
                    .child(
                        div()
                            .text_color(rgb(pal.fg(h.tone)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(h.text.clone())),
                    ),
            );
        if let Some(d) = &h.detail {
            card = card.child(self.muted(d.clone()));
        }
        if let Some(bar) = self.progress_bar(&self.progress.clone(), &self.status.clone()) {
            if self
                .progress
                .as_ref()
                .is_some_and(|p| p.variant == v.variant)
            {
                card = card.child(bar);
            }
        } else if saving_here {
            card = card.child(self.muted("Saving add-ons: reading every add-on file. The first save of a large set takes several minutes."));
        } else if working {
            card = card.child(self.muted("Working: this can take a while the first time."));
        }
        card = card.child(self.muted(match &v.current_addons {
            Some(a) => model::snapshot_line(now, a),
            None => "Add-ons: no snapshot yet".to_string(),
        }));
        card = card.child(self.muted(match &v.current_settings {
            Some(s) => model::snapshot_line(now, s),
            None => "Settings: no snapshot yet".to_string(),
        }));
        for w in &v.warnings {
            card = card.child(
                div()
                    .text_color(rgb(pal.fg(Tone::Help)))
                    .child(SharedString::from(w.clone())),
            );
        }
        for s in &v.superseded {
            card = card.child(self.muted(format!("Replaced by a newer save: {s}")));
        }
        if let Some(e) = &v.last_error {
            card = card.child(
                div()
                    .text_color(rgb(pal.fg(Tone::Error)))
                    .child(SharedString::from(e.clone())),
            );
        }
        if let Some(p) = v.prompt.clone() {
            let pc = self.prompt_view(i, v, &p, cx);
            card = card.child(pc);
        }
        if let Some(lost) = v.settings_lost {
            let busy = self.busy();
            let mut b = div()
                .p(u(12.))
                .rounded(u(8.))
                .border_1()
                .border_color(rgb(pal.fg(Tone::Help)))
                .flex()
                .flex_col()
                .gap(u(6.))
                .id(SharedString::from(format!("settings-lost-{i}")))
                .role(Role::Group)
                .aria_label("This computer's settings look lost")
                .child(self.title("This computer's settings look lost"))
                .child(self.muted(format!(
                    "This computer has {} settings files; the group has {}. Nothing was shared. Choose what should happen.",
                    lost.now, lost.group
                )));
            if busy {
                b = b.child(self.muted("Unavailable while working."));
            } else {
                let apply = self.btn(
                    &format!("lost-apply-{i}"),
                    model::ACT_APPLY_GROUP_SETTINGS,
                    Bk::Primary,
                    Act::ApplyGroupSettings(v.variant.clone()),
                    cx,
                );
                let share = self.btn(
                    &format!("lost-share-{i}"),
                    model::ACT_SHARE_SETTINGS_AS_THEY_ARE,
                    Bk::Secondary,
                    Act::ShareSettingsAsk {
                        variant: v.variant.clone(),
                        removed: lost.removed(),
                        now: lost.now,
                        group: lost.group,
                    },
                    cx,
                );
                b = b.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(u(8.))
                        .child(apply)
                        .child(share),
                );
            }
            card = card.child(b);
        }
        let save = if busy {
            self.btn_off(
                &format!("save-{i}"),
                "Save add-ons",
                "unavailable while working",
                cx,
            )
        } else {
            self.btn(
                &format!("save-{i}"),
                "Save add-ons",
                if v.no_snapshot_yet || v.addons_changed_here {
                    Bk::Primary
                } else {
                    Bk::Secondary
                },
                Act::SaveAsk(v.variant.clone()),
                cx,
            )
        };
        let mut row = div().flex().flex_wrap().gap(u(8.)).child(save);
        if v.can_undo_sync && !busy {
            row = row.child(self.btn(
                &format!("undo-sync-{i}"),
                "Undo last sync",
                Bk::Secondary,
                Act::UndoSyncAsk(v.variant.clone()),
                cx,
            ));
        }
        if v.can_undo_restore && !busy {
            row = row.child(self.btn(
                &format!("undo-restore-{i}"),
                "Undo restore",
                Bk::Secondary,
                Act::UndoRestoreAsk(v.variant.clone()),
                cx,
            ));
        }
        card.child(row).into_any_element()
    }

    /// The two R-08 prompts. Settings default to the newer copy; unsaved add-ons have no default.
    fn prompt_view(
        &mut self,
        i: usize,
        v: &VariantStatus,
        p: &Prompt,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = self.pal();
        let now = now_ms();
        let mut box_ = div()
            .p(u(12.))
            .rounded(u(8.))
            .border_1()
            .border_color(rgb(pal.fg(Tone::Help)))
            .flex()
            .flex_col()
            .gap(u(6.))
            .id(SharedString::from(format!("prompt-{i}")))
            .role(Role::Group);
        match p {
            Prompt::SettingsConflict { theirs, mine } => {
                let sel = self.effective_keep(&v.variant);
                box_ = box_
                    .aria_label("Choose which settings to keep")
                    .child(self.title("Two computers changed the settings"))
                    .child(self.muted("Settings are never mixed. Pick the one to keep; the other stays in History."));
                let t = self.toggle(
                    &format!("keep-theirs-{i}"),
                    &format!(
                        "{} — {}",
                        model::ACT_KEEP_GROUPS,
                        model::snapshot_line(now, theirs)
                    ),
                    sel == Keep::Theirs,
                    false,
                    Act::PickKeep {
                        variant: v.variant.clone(),
                        keep: Keep::Theirs,
                    },
                    cx,
                );
                let m = self.toggle(
                    &format!("keep-mine-{i}"),
                    &format!(
                        "{} — {}",
                        model::ACT_KEEP_MINE,
                        model::snapshot_line(now, mine)
                    ),
                    sel == Keep::Mine,
                    false,
                    Act::PickKeep {
                        variant: v.variant.clone(),
                        keep: Keep::Mine,
                    },
                    cx,
                );
                let go = self.btn(
                    &format!("keep-apply-{i}"),
                    model::ACT_APPLY_CHOICE,
                    Bk::Primary,
                    Act::ResolveSettings(v.variant.clone()),
                    cx,
                );
                box_ = box_.child(t).child(m).child(go);
            }
            Prompt::UnsavedAddons { shared } => {
                box_ = box_
                    .aria_label("This computer has add-ons that were never saved")
                    .child(self.title("This computer's add-ons were never saved"))
                    .child(self.muted(format!(
                        "The group has a snapshot ({}). Using it replaces this computer's add-ons, which are kept in recovery. Saving instead makes this computer's add-ons the new snapshot.",
                        model::snapshot_line(now, shared)
                    )));
                let a = self.btn(
                    &format!("unsaved-shared-{i}"),
                    model::ACT_USE_SHARED_ADDONS,
                    Bk::Secondary,
                    Act::ResolveUnsaved {
                        variant: v.variant.clone(),
                        choice: UnsavedChoice::UseShared,
                    },
                    cx,
                );
                let b = self.btn(
                    &format!("unsaved-mine-{i}"),
                    model::ACT_SAVE_MY_ADDONS,
                    Bk::Secondary,
                    Act::ResolveUnsaved {
                        variant: v.variant.clone(),
                        choice: UnsavedChoice::SaveMine,
                    },
                    cx,
                );
                box_ = box_.child(div().flex().gap(u(8.)).child(a).child(b));
            }
        }
        box_.into_any_element()
    }

    // ---- History ----

    fn history_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.pal();
        let now = now_ms();
        let vs = self.status.variants.clone();
        let mut col = div()
            .flex()
            .flex_col()
            .gap(u(12.))
            .child(self.page_title("History"));
        if vs.is_empty() {
            return col
                .child(self.muted("Nothing to show yet."))
                .into_any_element();
        }
        self.hist_variant = self.hist_variant.min(vs.len() - 1);
        if vs.len() > 1 {
            let mut picker = div()
                .id("histvar-group")
                .flex()
                .gap(u(8.))
                .role(Role::Group)
                .aria_label("Game version");
            for (i, v) in vs.iter().enumerate() {
                let on = i == self.hist_variant;
                let b = self
                    .rov_row(
                        "histvar",
                        i,
                        vs.len(),
                        &format!("histvar-{i}"),
                        format!("{}{}", v.label, if on { ", selected" } else { "" }),
                        Act::HistoryVariant(i),
                        cx,
                    )
                    .px(u(12.))
                    .h(u(34.))
                    .flex()
                    .items_center()
                    .bg(rgb(if on { pal.selected } else { pal.surface }))
                    .child(SharedString::from(v.label.clone()));
                picker = picker.child(b);
            }
            col = col.child(picker);
        }
        let v = vs[self.hist_variant].clone();
        let (addons, settings) = self.history.get(&v.variant).cloned().unwrap_or_default();
        col = col.child(self.muted(
            "Each restore point is a settings snapshot with the add-ons it was saved with. Restoring makes every computer follow it.",
        ));
        let busy = self.busy();
        let mut rp = self.card().child(self.title("Restore points"));
        if settings.is_empty() {
            rp = rp.child(self.muted("No saved snapshots yet."));
        }
        for (i, e) in settings.iter().enumerate() {
            let row = self.history_row(i, e, &v, now, busy, true, cx);
            rp = rp.child(row);
        }
        col = col.child(rp);
        let mut ad = self.card().child(self.title("Add-ons snapshots"));
        if addons.is_empty() {
            ad = ad.child(self.muted("No saved add-ons yet."));
        }
        for (i, e) in addons.iter().enumerate() {
            let row = self.history_row(i, e, &v, now, busy, false, cx);
            ad = ad.child(row);
        }
        col.child(ad).into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn history_row(
        &mut self,
        i: usize,
        e: &HistoryEntry,
        v: &VariantStatus,
        now: i64,
        busy: bool,
        restorable_kind: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, detail) =
            model::history_row_text(now, e, wow_sync_adapters::sysinfo::local_offset_minutes());
        let line = title.clone();
        let mut row = div().flex().items_center().gap(u(10.)).py(u(4.)).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(SharedString::from(title.clone()))
                .child(self.muted(detail)),
        );
        if model::offers_restore(e, restorable_kind) {
            let key = format!("restore-{}-{i}", v.variant);
            let b = if busy {
                self.btn_off(&key, "Restore", "unavailable while working", cx)
            } else {
                self.btn(
                    &key,
                    "Restore",
                    Bk::Secondary,
                    Act::RestoreAsk {
                        variant: v.variant.clone(),
                        id: e.info.id.clone(),
                        what: line,
                    },
                    cx,
                )
            };
            row = row.child(b);
        }
        row.into_any_element()
    }

    // ---- Computers ----

    fn computers_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let now = now_ms();
        let mut by_name: BTreeMap<String, Vec<(String, ComputerRow)>> = BTreeMap::new();
        for v in &self.status.variants {
            for c in &v.computers {
                by_name
                    .entry(c.name.clone())
                    .or_default()
                    .push((v.label.clone(), c.clone()));
            }
        }
        let mut col = div()
            .flex()
            .flex_col()
            .gap(u(12.))
            .child(self.page_title("Computers"))
            .child(self.muted("A computer that has not been heard from lately shows when it was last seen, never a state."));
        if by_name.is_empty() {
            col = col.child(self.muted("No computers reported yet."));
        }
        for (i, (name, rows)) in by_name.into_iter().enumerate() {
            let this = rows.iter().any(|(_, r)| r.is_this);
            let mut c = self.card().child(self.title(&if this {
                format!("{name} (this computer)")
            } else {
                name.clone()
            }));
            for (label, r) in &rows {
                c = c.child(self.muted(format!("{label}: {}", model::computer_line(now, r))));
            }
            let rm = self.btn(
                &format!("remove-computer-{i}"),
                "Remove computer",
                Bk::Secondary,
                Act::RemoveComputerAsk(name),
                cx,
            );
            col = col.child(c.child(div().flex().child(rm)));
        }
        col.into_any_element()
    }

    // ---- Settings ----

    fn settings_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut col = div()
            .flex()
            .flex_col()
            .gap(u(14.))
            .child(self.page_title("Settings"));
        let Some(info) = self.info.clone() else {
            return col
                .child(self.muted("Reading this computer's setup…"))
                .into_any_element();
        };

        let mut folders = self
            .card()
            .child(self.title("Folders"))
            .child(self.muted(format!("Computer name: {}", info.name)));
        for (i, v) in info.variants.iter().enumerate() {
            folders = folders.child(self.muted(format!(
                "{} folder: {}",
                v.label,
                v.install_root.display()
            )));
            if let Some((cv, path, chk)) =
                self.wow_check.clone().filter(|(cv, _, _)| *cv == v.folder)
            {
                let _ = cv;
                folders = folders.child(self.muted(format!("{}: {}", path.display(), chk.message)));
                if chk.ok {
                    folders = folders.child(self.btn(
                        &format!("use-wow-{i}"),
                        "Use this folder",
                        Bk::Primary,
                        Act::UseWow,
                        cx,
                    ));
                }
            }
            folders = folders.child(self.btn(
                &format!("pick-wow-{i}"),
                &format!("Change {} folder…", v.label),
                Bk::Secondary,
                Act::PickWow(v.folder.clone()),
                cx,
            ));
        }
        folders = folders.child(self.muted(format!("Dropbox folder: {}", info.dropbox.display())));
        if let Some((path, chk)) = self.dropbox_check.clone() {
            folders = folders.child(self.muted(format!("{}: {}", path.display(), chk.message)));
            if chk.ok {
                folders = folders.child(self.btn(
                    "use-dropbox",
                    "Use this folder",
                    Bk::Primary,
                    Act::UseDropbox,
                    cx,
                ));
            }
        }
        folders = folders.child(self.btn(
            "pick-dropbox",
            "Change Dropbox folder…",
            Bk::Secondary,
            Act::PickDropbox,
            cx,
        ));
        col = col.child(folders);

        let mut group = self
            .card()
            .child(self.title("Group"))
            .child(self.muted(format!("This computer is in the group “{}”.", info.group)));
        let groups = self.groups.clone();
        for (i, g) in groups.iter().enumerate() {
            let here = g.group == info.group;
            let mut line =
                div()
                    .flex()
                    .items_center()
                    .gap(u(10.))
                    .child(div().flex_1().min_w_0().child(SharedString::from(format!(
                        "{} — {}",
                        g.group,
                        if g.computers.is_empty() {
                            "no computers".to_string()
                        } else {
                            g.computers.join(", ")
                        }
                    ))));
            if here {
                line = line.child(self.muted("current group"));
            } else {
                line = line.child(self.btn(
                    &format!("switch-{i}"),
                    "Switch to this group",
                    Bk::Secondary,
                    Act::SwitchGroupAsk(GroupChoice::Join {
                        group: g.group.clone(),
                    }),
                    cx,
                ));
            }
            group = group.child(line);
        }
        group = group.child(self.btn(
            "new-group",
            "Start a new group",
            Bk::Secondary,
            Act::SwitchGroupAsk(GroupChoice::New {
                name: "My add-ons".into(),
            }),
            cx,
        ));
        col = col.child(group);

        let mut keep = self
            .card()
            .child(self.title("Snapshots to keep"))
            .child(self.muted("The current snapshot plus this many earlier ones, at least 1."));
        for (addons, label, n) in [
            (true, "Add-ons", info.retention_addons),
            (false, "Settings", info.retention_settings),
        ] {
            let key = if addons { "ret-a" } else { "ret-s" };
            let minus = if n <= 1 {
                self.btn_off(
                    &format!("{key}-minus"),
                    "−",
                    "already at the minimum of 1",
                    cx,
                )
            } else {
                self.btn(
                    &format!("{key}-minus"),
                    "−",
                    Bk::Secondary,
                    Act::Retention { addons, delta: -1 },
                    cx,
                )
            };
            let plus = self.btn(
                &format!("{key}-plus"),
                "+",
                Bk::Secondary,
                Act::Retention { addons, delta: 1 },
                cx,
            );
            keep = keep.child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(10.))
                    .child(div().w(u(100.)).child(SharedString::from(label)))
                    .child(minus)
                    .child(
                        div()
                            .w(u(30.))
                            .flex()
                            .justify_center()
                            .child(SharedString::from(n.to_string())),
                    )
                    .child(plus),
            );
        }
        col = col.child(keep);

        col = col.child(self.card().child(self.title("Local backups")).child(self.muted(
            format!(
                "Folders replaced by a sync are kept in a .wowsync folder inside each game version, {} now. They are removed when this computer leaves the group.",
                wow_sync_snap::util::human_bytes(info.local_backup_bytes)
            ),
        )));

        let mut app = self.card().child(self.title("This app"));
        let a = self.autostart;
        app = app.child(self.toggle(
            "autostart",
            "Start with Windows",
            a,
            true,
            Act::ToggleAutostart,
            cx,
        ));
        let cq = self.closing_quits;
        app = app.child(self.toggle(
            "closing-quits",
            "Closing the window quits WoW Sync (otherwise it keeps running in the tray)",
            cq,
            true,
            Act::ToggleClosingQuits,
            cx,
        ));
        let mut themes = div()
            .id("theme-group")
            .flex()
            .gap(u(8.))
            .role(Role::Group)
            .aria_label("Theme");
        let pal = self.pal();
        for (i, t) in [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark]
            .into_iter()
            .enumerate()
        {
            let on = self.theme == t;
            themes = themes.child(
                self.rov_row(
                    "theme",
                    i,
                    3,
                    &format!("theme-{i}"),
                    format!("{}{}", t.label(), if on { ", selected" } else { "" }),
                    Act::Theme(t),
                    cx,
                )
                .px(u(12.))
                .h(u(34.))
                .flex()
                .items_center()
                .bg(rgb(if on { pal.selected } else { pal.surface }))
                .child(SharedString::from(t.label())),
            );
        }
        app = app.child(themes);
        app = app.child(self.btn(
            "explain-close",
            "Explain what closing does again",
            Bk::Secondary,
            Act::ExplainCloseAgain,
            cx,
        ));
        col = col.child(app);

        if info.v04_data_present {
            let c = self
                .card()
                .child(self.title("Old v0.4 data"))
                .child(self.muted("Version 0.4 left its own files in Dropbox. They are not used any more and are never removed unless you choose to."))
                .child(self.btn(
                    "remove-v04",
                    "Remove old v0.4 data from Dropbox…",
                    Bk::Secondary,
                    Act::RemoveV04Ask,
                    cx,
                ));
            col = col.child(c);
        }
        col.into_any_element()
    }

    // ---- About ----

    fn about_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut col = div()
            .flex()
            .flex_col()
            .gap(u(14.))
            .child(self.page_title("About"));
        let ver = env!("CARGO_PKG_VERSION");
        let mut c = self
            .card()
            .child(self.title(&format!("WoW Sync {ver}")))
            .child(self.muted("Keeps your add-ons and settings the same on every computer you play on, through Dropbox."));
        let view = self.updates.as_ref().map(|u| u.view());
        match &view {
            Some(v) => {
                if let Some(t) = &v.text {
                    c = c.child(self.muted(t.clone()));
                }
                c = c.child(self.btn(
                    "check-updates",
                    if v.checking {
                        "Checking…"
                    } else {
                        "Check for updates"
                    },
                    Bk::Secondary,
                    Act::CheckUpdates,
                    cx,
                ));
                if v.release_url.is_some() {
                    c = c.child(self.btn(
                        "open-release",
                        "Open the release page",
                        Bk::Link,
                        Act::OpenRelease,
                        cx,
                    ));
                }
            }
            None => c = c.child(self.muted("Update checks are off in developer mode.")),
        }
        c = c
            .child(self.btn(
                "open-data",
                "Open this app's data folder",
                Bk::Secondary,
                Act::OpenDataFolder,
                cx,
            ))
            .child(self.btn(
                "open-shared",
                "Open the shared folder",
                Bk::Secondary,
                Act::OpenSharedFolder,
                cx,
            ));
        col = col.child(c);
        col.into_any_element()
    }

    // ---- first-run setup ----

    pub fn setup_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.pal();
        let mut col = div()
            .id("setup-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(u(24.))
            .flex()
            .flex_col()
            .gap(u(14.))
            .child(self.page_title("Set up this computer"))
            .child(self.muted("WoW Sync looks only; nothing is changed until you press Set up."));
        if let Some(why) = self.status.upgrade_problem.clone() {
            col = col.child(
                div()
                    .p(u(10.))
                    .rounded(u(8.))
                    .border_1()
                    .border_color(rgb(pal.fg(Tone::Error)))
                    .child(SharedString::from(format!(
                        "Your earlier setup could not be carried over, so it must be set up again. {why}"
                    ))),
            );
        }
        if let Some((bad, n)) = self.notice.clone() {
            col = col.child(
                div()
                    .p(u(10.))
                    .rounded(u(8.))
                    .border_1()
                    .border_color(rgb(if bad {
                        pal.fg(Tone::Error)
                    } else {
                        pal.divider
                    }))
                    .child(SharedString::from(n)),
            );
        }

        // Game version
        let mut game = self.card().child(self.title("1. Game version"));
        if self.setup.looking && self.setup.installs.is_empty() {
            game = game.child(self.muted("Looking for World of Warcraft…"));
        }
        let installs = self.setup.installs.clone();
        let n = installs.len();
        for (i, (root, folder)) in installs.iter().enumerate() {
            let on = self.setup.selected == Some(i);
            let row = self
                .rov_row(
                    "setup-game",
                    i,
                    n,
                    &format!("game-{i}"),
                    format!(
                        "{} {}{}",
                        root.display(),
                        folder,
                        if on { ", selected" } else { "" }
                    ),
                    Act::Setup(SetupAct::Select(i)),
                    cx,
                )
                .p(u(8.))
                .bg(rgb(if on { pal.selected } else { pal.surface }))
                .child(SharedString::from(format!(
                    "{}  ·  {}",
                    folder,
                    root.display()
                )));
            game = game.child(row);
        }
        if installs.is_empty() && !self.setup.looking {
            game = game.child(self.muted("No game was found automatically."));
            game = game.child(self.btn(
                "game-retry",
                "Look again",
                Bk::Secondary,
                Act::Setup(SetupAct::Retry),
                cx,
            ));
        }
        game = game.child(self.btn(
            "game-pick",
            "Choose the World of Warcraft folder…",
            Bk::Secondary,
            Act::Setup(SetupAct::PickGame),
            cx,
        ));
        if let Some((_, p)) = self.setup.preview.clone() {
            game = game.child(self.muted(format!(
                "{}{} · {} add-on folders",
                p.label,
                p.build_version.as_ref().map(|b| format!(" {b}")).unwrap_or_default(),
                p.addon_folders
            )));
            if let Some(r) = &p.refused {
                game = game.child(
                    div()
                        .text_color(rgb(pal.fg(Tone::Error)))
                        .child(SharedString::from(r.clone())),
                );
            }
            for d in &p.disclosures {
                game = game.child(self.muted(d.clone()));
            }
            if !p.recognized && p.refused.is_none() {
                let (idn, scp) = (self.setup.consent.identity, self.setup.consent.scope);
                game = game
                    .child(self.title("This game version is new to WoW Sync"))
                    .child(self.toggle(
                        "consent-identity",
                        &format!("This is {} and I want to sync it.", p.label),
                        idn,
                        false,
                        Act::Setup(SetupAct::Identity),
                        cx,
                    ))
                    .child(self.toggle(
                        "consent-scope",
                        &format!(
                            "The {} add-on folders listed above are the ones to sync.",
                            p.addon_folders
                        ),
                        scp,
                        false,
                        Act::Setup(SetupAct::Scope),
                        cx,
                    ));
            }
        } else if self.setup.previewing {
            game = game.child(self.muted("Checking this game folder (read only)…"));
        }
        col = col.child(game);

        // Dropbox
        let mut dbx = self.card().child(self.title("2. Dropbox folder"));
        match &self.setup.dropbox {
            Some(p) => dbx = dbx.child(SharedString::from(p.display().to_string())),
            None => dbx = dbx.child(self.muted("Dropbox was not found. Choose its folder.")),
        }
        let found = self.setup.dropbox_found.clone();
        if found.len() > 1 {
            for (i, p) in found.iter().enumerate() {
                dbx = dbx.child(self.btn(
                    &format!("dbx-{i}"),
                    &format!("Use {}", p.display()),
                    Bk::Link,
                    Act::Setup(SetupAct::UseDropbox(i)),
                    cx,
                ));
            }
        }
        dbx = dbx.child(self.btn(
            "dbx-pick",
            "Change…",
            Bk::Secondary,
            Act::Setup(SetupAct::PickDropbox),
            cx,
        ));
        col = col.child(dbx);

        // Group
        let mut grp = self.card().child(self.title("3. Group"));
        let new_on = self.setup.group.is_none();
        let name = self.setup.group_name.clone();
        grp = grp.child(self.toggle(
            "group-new",
            &format!("Start a new group “{name}”"),
            new_on,
            false,
            Act::Setup(SetupAct::NewGroup),
            cx,
        ));
        let groups = self.setup.groups.clone();
        for (i, g) in groups.iter().enumerate() {
            let on = self.setup.group == Some(i);
            grp = grp.child(self.toggle(
                &format!("group-{i}"),
                &format!("Join “{}” ({})", g.group, g.computers.join(", ")),
                on,
                false,
                Act::Setup(SetupAct::Join(i)),
                cx,
            ));
        }
        col = col.child(grp);

        let ready = self.setup_ready();
        let go = if self.setup.working {
            self.btn_off("setup-go", "Setting up…", "working", cx)
        } else if ready {
            self.btn(
                "setup-go",
                "Set up",
                Bk::Primary,
                Act::Setup(SetupAct::SetUp),
                cx,
            )
        } else {
            self.btn_off(
                "setup-go",
                "Set up",
                "choose a game version and a Dropbox folder first",
                cx,
            )
        };
        col.child(div().flex().child(go)).into_any_element()
    }

    fn setup_ready(&self) -> bool {
        let s = &self.setup;
        let Some((_, p)) = &s.preview else {
            return false;
        };
        s.dropbox.is_some()
            && p.refused.is_none()
            && (p.recognized || (s.consent.identity && s.consent.scope))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_settings_page_offers_no_retention_below_one() {
        assert_eq!(
            crate::model::parse_retention("0"),
            Err("Keep at least 1 snapshot.")
        );
    }
}
