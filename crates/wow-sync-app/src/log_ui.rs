//! Activity > Log: the diagnostic log, live (D-34 Q12-3). Data comes from `log_tail`.

use crate::app::{Act, Bk, Shell};
use crate::log_tail::LogFilter;
use crate::ui::u;
use gpui::accesskit::Role;
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, FontWeight, SharedString};

pub const FILTER_LABELS: [&str; 2] = ["All", "Warnings and errors"];

/// The accessible name of the log region.
pub fn region_label(shown: usize, filter: LogFilter) -> String {
    let what = match filter {
        LogFilter::All => "lines",
        LogFilter::WarningsAndErrors => "warnings and errors",
    };
    format!("Log, {shown} {what}, newest last")
}

impl Shell {
    pub fn log_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.pal();
        let filter = self.log_filter;
        let lines: Vec<(String, bool)> = self
            .log_tail
            .visible(filter)
            .into_iter()
            .map(|l| (l.to_string(), crate::log_tail::is_warning_or_error(l)))
            .collect();
        let sh = self.scroll("log");
        if self.log_follow {
            sh.scroll_to_bottom();
        }

        let mut filters = div()
            .id("filter-log")
            .flex()
            .gap(u(8.))
            .role(Role::Group)
            .aria_label("Filter the log");
        for (i, l) in FILTER_LABELS.iter().enumerate() {
            let on = (filter == LogFilter::WarningsAndErrors) as usize == i;
            let b = self
                .rov_row(
                    "logfilter",
                    i,
                    2,
                    &format!("logfilter-{i}"),
                    format!("{l}{}", if on { ", selected" } else { "" }),
                    Act::SetLogFilter(i as u8),
                    cx,
                )
                .role(Role::Button)
                .aria_toggled(if on {
                    gpui::accesskit::Toggled::True
                } else {
                    gpui::accesskit::Toggled::False
                })
                .px(u(12.))
                .h(u(34.))
                .flex()
                .items_center()
                .bg(rgb(if on { pal.selected } else { pal.surface }))
                .child(SharedString::from(l.to_string()));
            filters = filters.child(b);
        }

        let copy = self.btn("log-copy", "Copy", Bk::Secondary, Act::CopyLog, cx);
        let open = self.btn(
            "log-open",
            "Open log file",
            Bk::Secondary,
            Act::OpenLogFile,
            cx,
        );
        let latest = (!self.log_follow).then(|| {
            self.btn(
                "log-latest",
                "Jump to newest",
                Bk::Secondary,
                Act::LogJumpToLatest,
                cx,
            )
        });
        let bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(u(10.))
            .child(filters)
            .child(div().flex_1())
            .children(latest)
            .child(copy)
            .child(open);

        let shown = lines.len();
        let empty = if self.log_tail.len() == 0 {
            Some("The log is empty so far.")
        } else if shown == 0 {
            Some("No warnings or errors in the recent log.")
        } else {
            None
        };
        let rows = lines.into_iter().map(|(text, bad)| {
            div()
                .px(u(8.))
                .py(u(1.))
                .text_size(u(12.))
                .when(bad, |d| {
                    d.font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(pal.fg(crate::theme::Tone::Help)))
                })
                .child(SharedString::from(text))
        });
        let list = div()
            .id("log-lines")
            .role(Role::Log)
            .aria_label(SharedString::from(region_label(shown, filter)))
            .h(u(420.))
            .overflow_y_scroll()
            .track_scroll(&sh)
            .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
                let dy = f32::from(ev.delta.pixel_delta(px(16.)).y);
                let sh = this.scroll("log");
                if dy > 0.0 {
                    this.log_follow = false;
                } else if dy < 0.0 {
                    let left = f32::from(sh.max_offset().y) + f32::from(sh.offset().y);
                    if left + dy <= 24.0 {
                        this.log_follow = true;
                    }
                }
                cx.notify();
            }))
            .rounded(u(8.))
            .bg(rgb(pal.surface))
            .border_1()
            .border_color(rgb(pal.divider))
            .flex()
            .flex_col()
            .children(rows)
            .when_some(empty, |d, t| d.child(self.muted(t)));

        div()
            .flex()
            .flex_col()
            .gap(u(10.))
            .child(self.muted(
                "What WoW Sync is doing, newest at the bottom. It holds no names or file contents.",
            ))
            .child(bar)
            .child(list)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_name_says_what_is_shown() {
        assert_eq!(region_label(3, LogFilter::All), "Log, 3 lines, newest last");
        assert!(region_label(1, LogFilter::WarningsAndErrors).contains("warnings and errors"));
    }
}
