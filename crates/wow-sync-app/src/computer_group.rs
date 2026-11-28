//! Settings > "Computer and group" (D-34 Q12-2): what this computer is set up with, and the
//! three changes that can be made later. This file holds the wording and rules; the window
//! code only draws them and the sync thread performs them.

/// One computer in the group, as shown in the member list.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Member {
    pub name: String,
    pub last_seen: Option<String>,
    pub this_computer: bool,
}

/// A group found in this Dropbox folder.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct GroupRow {
    pub id: String,
    pub name: String,
    pub members: usize,
    pub current: bool,
}

/// Everything the section shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Info {
    pub wow_folder: String,
    pub variant: String,
    pub provider_folder: String,
    pub group: String,
    pub computer: String,
    pub members: Vec<Member>,
    pub groups: Vec<GroupRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    WowFolder,
    ProviderFolder,
    SwitchGroup { id: String, name: String },
}

/// What a picked folder turned out to be, shown before the user confirms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A game folder that passed the setup checks, with its game variant.
    Wow { folder: String, variant: String },
    /// A game folder the setup checks refused, with the plain reason.
    WowRefused { reason: String },
    /// A Dropbox folder; `group_found` says whether this group is in it.
    Provider { folder: String, group_found: bool },
    /// A Dropbox folder that could not be read.
    ProviderProblem { reason: String },
}

/// The confirmation in front of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirm {
    pub title: String,
    pub lines: Vec<String>,
    /// `None` when nothing may be confirmed (a refused folder, a group that is not there).
    pub confirm_label: Option<String>,
    /// Why the change cannot go ahead right now, such as WoW running.
    pub blocked: Option<String>,
}

pub const WOW_RUNNING: &str =
    "WoW is running. Close the game first: this change would touch game files.";

/// Whether the change would be followed by a game-file change (and so waits for WoW to close).
pub fn touches_game_files(c: &Change, picked: Option<&Picked>) -> bool {
    let follows = matches!(c, Change::WowFolder | Change::SwitchGroup { .. });
    follows && !matches!(picked, Some(Picked::WowRefused { .. }))
}

pub fn blocked_reason(c: &Change, picked: Option<&Picked>, wow_running: bool) -> Option<String> {
    (wow_running && touches_game_files(c, picked)).then(|| WOW_RUNNING.to_string())
}

/// The confirmation for a change. `picked` is the folder result for the two folder changes.
pub fn confirm_for(c: &Change, info: &Info, picked: Option<&Picked>, wow_running: bool) -> Confirm {
    let blocked = blocked_reason(c, picked, wow_running);
    match (c, picked) {
        (Change::WowFolder, Some(Picked::Wow { folder, variant })) => Confirm {
            title: "Change the WoW folder?".into(),
            lines: vec![
                format!("From: {}", or_none(&info.wow_folder)),
                format!("To: {folder} ({variant})"),
                "Your add-ons stay in the group. This computer checks the new folder and \
                 syncs it from now on."
                    .into(),
            ],
            confirm_label: Some("Change WoW folder".into()),
            blocked,
        },
        (Change::WowFolder, Some(Picked::WowRefused { reason })) => Confirm {
            title: "That folder can't be used".into(),
            lines: vec![reason.clone()],
            confirm_label: None,
            blocked: None,
        },
        (
            Change::ProviderFolder,
            Some(Picked::Provider {
                folder,
                group_found: true,
            }),
        ) => Confirm {
            title: "Change the Dropbox folder?".into(),
            lines: vec![
                format!("From: {}", or_none(&info.provider_folder)),
                format!("To: {folder}"),
                format!(
                    "The group \"{}\" was found there, so this computer carries on in it \
                     and nothing is re-enrolled.",
                    info.group
                ),
            ],
            confirm_label: Some("Change Dropbox folder".into()),
            blocked,
        },
        (
            Change::ProviderFolder,
            Some(Picked::Provider {
                folder,
                group_found: false,
            }),
        ) => Confirm {
            title: "The group isn't in that folder".into(),
            lines: vec![
                format!(
                    "The group \"{}\" was not found in {folder}. Nothing was changed.",
                    info.group
                ),
                "Pick the folder Dropbox syncs the group into, or switch to a group that \
                     is in the folder you want."
                    .into(),
            ],
            confirm_label: None,
            blocked: None,
        },
        (Change::ProviderFolder, Some(Picked::ProviderProblem { reason })) => Confirm {
            title: "That folder can't be read".into(),
            lines: vec![reason.clone(), "Nothing was changed.".into()],
            confirm_label: None,
            blocked: None,
        },
        (Change::SwitchGroup { name, .. }, _) => Confirm {
            title: format!("Switch to \"{name}\"?"),
            lines: switch_lines(&info.group, name),
            confirm_label: Some(format!("Leave \"{}\" and switch", info.group)),
            blocked,
        },
        _ => Confirm {
            title: "Nothing to confirm".into(),
            lines: Vec::new(),
            confirm_label: None,
            blocked: None,
        },
    }
}

/// Exactly what switching groups does, in order.
pub fn switch_lines(current: &str, target: &str) -> Vec<String> {
    vec![
        format!("This computer leaves \"{current}\"."),
        format!("Its history in \"{current}\" is kept."),
        format!("It then goes through setup for \"{target}\", with guided enrollment."),
    ]
}

/// What the runtime reports, in the section's words.
pub fn info_from(
    i: &wow_sync_runtime::ComputerInfo,
    groups: &[wow_sync_runtime::GroupListing],
    now_ms: i64,
) -> Info {
    Info {
        wow_folder: i.wow_folder.display().to_string(),
        variant: i.variant_label.clone(),
        provider_folder: i.provider_folder.display().to_string(),
        group: i.group_name.clone(),
        computer: i.computer_name.clone(),
        members: i
            .members
            .iter()
            .filter(|m| !m.retired)
            .map(|m| Member {
                name: m.name.clone(),
                last_seen: m
                    .last_seen_unix_ms
                    .map(|t| crate::world::rel((now_ms - t) / 1000)),
                this_computer: m.this_computer,
            })
            .collect(),
        groups: groups
            .iter()
            .map(|g| GroupRow {
                id: g.id.as_str().to_string(),
                name: g.name.clone(),
                members: g.members,
                current: g.current,
            })
            .collect(),
    }
}

pub fn picked_from_wow(folder: &str, c: &wow_sync_runtime::WowFolderCheck) -> Picked {
    use wow_sync_runtime::WowFolderCheck as W;
    match c {
        W::Usable { variant_label, .. } => Picked::Wow {
            folder: folder.to_string(),
            variant: variant_label.clone(),
        },
        W::DifferentVariant {
            variant_label,
            reason,
        } => Picked::WowRefused {
            reason: format!(
                "{reason} That folder is {variant_label}. To use it, switch to a group for it."
            ),
        },
        W::Refused { reason } => Picked::WowRefused {
            reason: reason.clone(),
        },
    }
}

pub fn picked_from_provider(folder: &str, c: &wow_sync_runtime::ProviderFolderCheck) -> Picked {
    use wow_sync_runtime::ProviderFolderCheck as P;
    match c {
        P::SameGroup { .. } => Picked::Provider {
            folder: folder.to_string(),
            group_found: true,
        },
        P::GroupMissing { .. } | P::NotAMember => Picked::Provider {
            folder: folder.to_string(),
            group_found: false,
        },
        P::Problem { reason } => Picked::ProviderProblem {
            reason: reason.clone(),
        },
    }
}

fn or_none(s: &str) -> &str {
    if s.is_empty() {
        "not set"
    } else {
        s
    }
}

/// A member row: "LAPTOP (this computer), last seen 5 minutes ago".
pub fn member_line(m: &Member) -> String {
    let seen = match (&m.last_seen, m.this_computer) {
        (_, true) => "this computer".to_string(),
        (Some(t), false) => format!("last seen {t}"),
        (None, false) => "not seen yet".to_string(),
    };
    format!("{}, {seen}", m.name)
}

pub fn group_line(g: &GroupRow) -> String {
    let n = format!(
        "{} computer{}",
        g.members,
        if g.members == 1 { "" } else { "s" }
    );
    if g.current {
        format!("{} (this computer's group), {n}", g.name)
    } else {
        format!("{}, {n}", g.name)
    }
}

/// The notice shown once an operation has finished.
pub fn result_notice(c: &Change, ok: bool, detail: &str) -> String {
    let what = match c {
        Change::WowFolder => "Changing the WoW folder",
        Change::ProviderFolder => "Changing the Dropbox folder",
        Change::SwitchGroup { .. } => "Switching groups",
    };
    if ok {
        let d = if detail.is_empty() { "Done." } else { detail };
        format!("{what}: {d}")
    } else {
        let d = if detail.is_empty() {
            "Nothing was changed."
        } else {
            detail
        };
        format!("{what} did not work. {d}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> Info {
        Info {
            wow_folder: "D:\\Game\\_retail_".into(),
            variant: "Retail".into(),
            provider_folder: "D:\\Dropbox\\WoWSync".into(),
            group: "Raid team".into(),
            computer: "LAPTOP".into(),
            members: vec![],
            groups: vec![],
        }
    }

    #[test]
    fn switching_says_exactly_what_happens() {
        let c = confirm_for(
            &Change::SwitchGroup {
                id: "g2".into(),
                name: "Alts".into(),
            },
            &info(),
            None,
            false,
        );
        let t = c.lines.join(" ");
        assert!(t.contains("leaves \"Raid team\""), "{t}");
        assert!(t.contains("history in \"Raid team\" is kept"), "{t}");
        assert!(t.contains("setup for \"Alts\""), "{t}");
        assert!(t.contains("guided enrollment"), "{t}");
        assert!(c.confirm_label.is_some());
    }

    #[test]
    fn a_game_file_change_is_blocked_while_wow_runs_and_a_dropbox_change_is_not() {
        let sw = Change::SwitchGroup {
            id: "g".into(),
            name: "Alts".into(),
        };
        assert_eq!(
            blocked_reason(&sw, None, true).as_deref(),
            Some(WOW_RUNNING)
        );
        assert!(blocked_reason(&sw, None, false).is_none());
        assert!(blocked_reason(&Change::WowFolder, None, true).is_some());
        assert!(blocked_reason(&Change::ProviderFolder, None, true).is_none());
    }

    #[test]
    fn a_missing_group_is_said_plainly_and_cannot_be_confirmed() {
        let c = confirm_for(
            &Change::ProviderFolder,
            &info(),
            Some(&Picked::Provider {
                folder: "E:\\Other".into(),
                group_found: false,
            }),
            false,
        );
        assert!(c.confirm_label.is_none());
        assert!(c.lines[0].contains("was not found"), "{:?}", c.lines);
        let ok = confirm_for(
            &Change::ProviderFolder,
            &info(),
            Some(&Picked::Provider {
                folder: "E:\\Other".into(),
                group_found: true,
            }),
            false,
        );
        assert!(ok.confirm_label.is_some());
        assert!(ok.lines.join(" ").contains("was found"));
    }

    #[test]
    fn a_refused_wow_folder_shows_the_reason_and_no_confirm_button() {
        let c = confirm_for(
            &Change::WowFolder,
            &info(),
            Some(&Picked::WowRefused {
                reason: "That is not a game folder.".into(),
            }),
            true,
        );
        assert!(c.confirm_label.is_none());
        assert!(c.blocked.is_none());
        assert_eq!(c.lines, vec!["That is not a game folder.".to_string()]);
    }

    #[test]
    fn member_and_group_lines_read_plainly() {
        assert_eq!(
            member_line(&Member {
                name: "LAPTOP".into(),
                last_seen: None,
                this_computer: true
            }),
            "LAPTOP, this computer"
        );
        assert_eq!(
            member_line(&Member {
                name: "DESK".into(),
                last_seen: Some("5 minutes ago".into()),
                this_computer: false
            }),
            "DESK, last seen 5 minutes ago"
        );
        assert_eq!(
            group_line(&GroupRow {
                id: "g".into(),
                name: "Alts".into(),
                members: 1,
                current: false
            }),
            "Alts, 1 computer"
        );
    }

    #[test]
    fn a_result_notice_names_the_change() {
        assert!(result_notice(&Change::WowFolder, false, "").contains("did not work"));
        assert!(result_notice(&Change::ProviderFolder, true, "").ends_with("Done."));
    }

    #[test]
    fn runtime_answers_become_what_the_section_shows() {
        use wow_sync_runtime::{ComputerInfo, MemberInfo, ProviderFolderCheck, WowFolderCheck};
        let ci = ComputerInfo {
            wow_folder: "/g".into(),
            variant_folder: "_classic_era_".into(),
            variant_label: "WoW Classic Era".into(),
            provider_folder: "/d".into(),
            group_id: "a".repeat(32),
            group_name: "Home".into(),
            computer_id: "c1".into(),
            computer_name: "LAPTOP".into(),
            members: vec![
                MemberInfo {
                    computer_id: "c1".into(),
                    name: "LAPTOP".into(),
                    last_seen_unix_ms: None,
                    this_computer: true,
                    retired: false,
                },
                MemberInfo {
                    computer_id: "c2".into(),
                    name: "OLD".into(),
                    last_seen_unix_ms: Some(0),
                    this_computer: false,
                    retired: true,
                },
                MemberInfo {
                    computer_id: "c3".into(),
                    name: "DESK".into(),
                    last_seen_unix_ms: Some(1_000_000 - 300_000),
                    this_computer: false,
                    retired: false,
                },
            ],
        };
        let i = info_from(&ci, &[], 1_000_000);
        assert_eq!(i.members.len(), 2);
        assert_eq!(member_line(&i.members[1]), "DESK, last seen 5 min ago");

        let other = WowFolderCheck::DifferentVariant {
            variant_label: "WoW Retail".into(),
            reason: "Different game.".into(),
        };
        let Picked::WowRefused { reason } = picked_from_wow("/x", &other) else {
            panic!("a different variant must be refused");
        };
        assert!(reason.contains("WoW Retail") && reason.contains("switch"));
        assert!(matches!(
            picked_from_provider("/x", &ProviderFolderCheck::NotAMember),
            Picked::Provider {
                group_found: false,
                ..
            }
        ));
        let c = confirm_for(
            &Change::ProviderFolder,
            &i,
            Some(&picked_from_provider(
                "/x",
                &ProviderFolderCheck::Problem {
                    reason: "Cannot read it.".into(),
                },
            )),
            false,
        );
        assert!(c.confirm_label.is_none() && c.lines[0] == "Cannot read it.");
    }

    #[test]
    fn not_available_yet_is_shown_plainly() {
        let n = result_notice(
            &Change::SwitchGroup {
                id: "g".into(),
                name: "A".into(),
            },
            false,
            "not available yet",
        );
        assert!(n.contains("not available yet"));
    }
}
