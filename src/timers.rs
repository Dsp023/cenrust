//! Lightweight background `Instant` timers (`timer 5m tea`).

use crate::indexer::AppEntry;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ActiveTimer {
    #[allow(dead_code)]
    pub id: u64,
    pub label: String,
    #[allow(dead_code)]
    pub total: Duration,
    pub deadline: Instant,
}

impl ActiveTimer {
    pub fn remaining(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    #[allow(dead_code)]
    pub fn is_finished(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

#[derive(Default)]
pub struct TimerManager {
    next_id: u64,
    timers: Vec<ActiveTimer>,
}

impl TimerManager {
    pub fn start(&mut self, duration: Duration, label: String) -> ActiveTimer {
        self.next_id = self.next_id.wrapping_add(1);
        let timer = ActiveTimer {
            id: self.next_id,
            label,
            total: duration,
            deadline: Instant::now() + duration,
        };
        self.timers.push(timer.clone());
        timer
    }

    /// Removes and returns all finished timers.
    pub fn drain_finished(&mut self) -> Vec<ActiveTimer> {
        let mut finished = Vec::new();
        let now = Instant::now();
        let mut i = 0;
        while i < self.timers.len() {
            if now >= self.timers[i].deadline {
                finished.push(self.timers.remove(i));
            } else {
                i += 1;
            }
        }
        finished
    }

    pub fn active(&self) -> &[ActiveTimer] {
        &self.timers
    }

    pub fn next_wake(&self) -> Option<Duration> {
        self.timers.iter().map(ActiveTimer::remaining).min()
    }
}

/// Parses duration tokens such as `5m`, `30s`, `2h`, `1h30m`, or `90`.
pub fn parse_duration_spec(spec: &str) -> Option<Duration> {
    let trimmed = spec.trim().to_lowercase();
    if trimmed.is_empty() {
        return None;
    }

    let mut total_secs: u64 = 0;
    let mut num_buf = String::new();
    let mut saw_any = false;

    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            num_buf.push(ch);
            continue;
        }
        if num_buf.is_empty() {
            if ch.is_whitespace() {
                continue;
            }
            return None;
        }
        let n: u64 = num_buf.parse().ok()?;
        num_buf.clear();
        let mult = match ch {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86_400,
            _ => return None,
        };
        total_secs = total_secs.checked_add(n.checked_mul(mult)?)?;
        saw_any = true;
    }

    if !num_buf.is_empty() {
        // Bare number defaults to minutes (only if no unit was already seen) or seconds after units.
        let n: u64 = num_buf.parse().ok()?;
        let mult = if saw_any { 1 } else { 60 };
        total_secs = total_secs.checked_add(n.checked_mul(mult)?)?;
        saw_any = true;
    }

    if saw_any && total_secs > 0 && total_secs <= 7 * 86_400 {
        Some(Duration::from_secs(total_secs))
    } else {
        None
    }
}

/// Parses `timer <duration> [label...]` into `(duration, label)`.
pub fn parse_timer_args(args: &str) -> Option<(Duration, String)> {
    let mut parts = args.split_whitespace();
    let first = parts.next()?;
    if let Some(d) = parse_duration_spec(first) {
        let mut rest: Vec<&str> = parts.collect();
        // Support `timer 1h 30m tea`
        let mut total = d;
        if let Some(second) = rest.first()
            && second.bytes().last().is_some_and(|b| b"smhd".contains(&b))
            && let Some(d2) = parse_duration_spec(second)
        {
            total = total.checked_add(d2)?;
            rest.remove(0);
        }
        let label = if rest.is_empty() {
            "Timer".to_string()
        } else {
            rest.join(" ")
        };
        return Some((total, label));
    }
    None
}

pub fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 && m > 0 {
        format!("{h}h {m}m")
    } else if h > 0 {
        format!("{h}h")
    } else if m > 0 && s > 0 {
        format!("{m}m {s}s")
    } else if m > 0 {
        format!("{m}m")
    } else {
        format!("{s}s")
    }
}

/// Returns actionable timer entry when the query starts with `timer`.
pub fn match_timer_command(trimmed: &str) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();
    if lower != "timer" && !lower.starts_with("timer ") {
        return None;
    }

    let args = if trimmed.len() > 5 {
        trimmed[6..].trim()
    } else {
        ""
    };

    if args.is_empty() {
        return Some(vec![AppEntry {
            id: "timer:prompt".to_string(),
            name: "Start a Timer...".to_string(),
            subtitle: "Try 'timer 5m tea' or 'timer 90s stretch'".to_string(),
            launch_target: String::new(),
            entry_type: "timer".to_string(),
            icon_png: None,
        }]);
    }

    match parse_timer_args(args) {
        Some((dur, label)) => {
            let human = format_duration(dur);
            Some(vec![AppEntry {
                id: format!("timer:start:{}:{label}", dur.as_secs()),
                name: format!("Start {human} timer: {label}"),
                subtitle: "Press Enter to start background countdown".to_string(),
                launch_target: format!("{}|{label}", dur.as_secs()),
                entry_type: "timer".to_string(),
                icon_png: None,
            }])
        }
        None => Some(vec![AppEntry {
            id: "timer:invalid".to_string(),
            name: format!("Could not parse duration '{args}'"),
            subtitle: "Examples: 'timer 5m tea', 'timer 30s', 'timer 1h standup'".to_string(),
            launch_target: String::new(),
            entry_type: "timer".to_string(),
            icon_png: None,
        }]),
    }
}

/// Sends a non-blocking native Windows toast notification when a timer finishes.
#[cfg(windows)]
pub fn notify_timer_done(label: &str) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let safe_label = label.replace('\'', "''");
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
         $template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
         $texts = $template.GetElementsByTagName('text'); \
         $texts.Item(0).AppendChild($template.CreateTextNode('Cenrust Timer')) > $null; \
         $texts.Item(1).AppendChild($template.CreateTextNode('{safe_label} is done!')) > $null; \
         $toast = [Windows.UI.Notifications.ToastNotification]::new($template); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Cenrust').Show($toast)"
    );

    std::thread::spawn(move || {
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    });
}

#[cfg(not(windows))]
pub fn notify_timer_done(_label: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duration_specs() {
        assert_eq!(parse_duration_spec("5m"), Some(Duration::from_secs(300)));
        assert_eq!(parse_duration_spec("30s"), Some(Duration::from_secs(30)));
        assert_eq!(parse_duration_spec("2h"), Some(Duration::from_secs(7200)));
        assert_eq!(
            parse_duration_spec("1h30m"),
            Some(Duration::from_secs(5400))
        );
        assert_eq!(parse_duration_spec("10"), Some(Duration::from_secs(600)));
        assert_eq!(parse_duration_spec("0s"), None);
        assert_eq!(parse_duration_spec("abc"), None);
    }

    #[test]
    fn parses_timer_args_with_label() {
        let (d, label) = parse_timer_args("5m tea").expect("valid timer");
        assert_eq!(d, Duration::from_secs(300));
        assert_eq!(label, "tea");

        let (d2, label2) = parse_timer_args("1h 15m meeting").expect("compound timer");
        assert_eq!(d2, Duration::from_secs(4500));
        assert_eq!(label2, "meeting");
    }

    #[test]
    fn timer_manager_drains_finished() {
        let mut mgr = TimerManager::default();
        mgr.start(Duration::from_millis(0), "instant".to_string());
        mgr.start(Duration::from_secs(60), "later".to_string());
        let done = mgr.drain_finished();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].label, "instant");
        assert_eq!(mgr.active().len(), 1);
    }
}
