use niri_ipc::Window;
use regex::{Regex, RegexBuilder};

pub enum WindowMatcher {
    Id(u64, String),
    Title(Regex, String),
    AppId(Regex, String),
    Pid(i32, String),
}

impl WindowMatcher {
    pub fn new_id(id: u64, description: String) -> Self {
        Self::Id(id, description)
    }

    pub fn new_title(regex: Regex, description: String) -> Self {
        Self::Title(regex, description)
    }

    pub fn new_app_id(regex: Regex, description: String) -> Self {
        Self::AppId(regex, description)
    }

    pub fn new_pid(pid: i32, description: String) -> Self {
        Self::Pid(pid, description)
    }

    pub fn matches(&self, window: &Window) -> bool {
        match self {
            Self::Id(id, _) => window.id == *id,
            Self::Title(regex, _) => window
                .title
                .as_deref()
                .map(|t| regex.is_match(t))
                .unwrap_or(false),
            Self::AppId(regex, _) => window
                .app_id
                .as_deref()
                .map(|a| regex.is_match(a))
                .unwrap_or(false),
            Self::Pid(pid, _) => window.pid == Some(*pid),
        }
    }

    pub fn description(&self) -> &str {
        match self {
            Self::Id(_, desc) => desc,
            Self::Title(_, desc) => desc,
            Self::AppId(_, desc) => desc,
            Self::Pid(_, desc) => desc,
        }
    }
}

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Target workspace (id, index, or name). If not provided, uses current workspace
    #[arg(value_name = "WORKSPACE")]
    pub workspace: Option<String>,

    /// Window ID to move (can be specified multiple times)
    #[arg(short = 'i', long, value_name = "ID")]
    pub id: Vec<String>,

    /// Window title regex pattern (can be specified multiple times)
    #[arg(short = 't', long, value_name = "PATTERN")]
    pub title: Vec<String>,

    /// App-ID regex pattern (can be specified multiple times)
    #[arg(short = 'a', long, value_name = "PATTERN")]
    pub app_id: Vec<String>,

    /// Process ID to move (can be specified multiple times)
    #[arg(short = 'p', long, value_name = "PID")]
    pub pid: Vec<String>,

    /// Don't follow focus after moving
    #[arg(short = 'f', long, default_value_t = false)]
    pub no_focus: bool,

    /// Verbose output
    #[arg(short = 'v', long, default_value_t = false)]
    pub verbose: bool,

    /// Case-sensitive regex matching (default: case-insensitive)
    #[arg(short = 'I', long, default_value_t = false)]
    pub case_sensitive: bool,

    /// Command to launch (process will be detached)
    #[arg(long, num_args = 1.., allow_hyphen_values = true)]
    pub command: Option<Vec<String>>,

    /// Timeout in seconds for window to appear (default: 10)
    #[arg(long, value_name = "SECONDS")]
    pub timeout: Option<u64>,

    /// Match currently focused window
    #[arg(short = 'c', long, default_value_t = false)]
    pub current: bool,
}

pub fn build_matchers(cli: &Cli) -> Vec<WindowMatcher> {
    let mut matchers = Vec::with_capacity(cli.id.len() + cli.title.len() + cli.app_id.len() + cli.pid.len());

    for id_str in &cli.id {
        if let Ok(id_num) = id_str.parse::<u64>() {
            let description = format!("ID '{}'", id_str);
            matchers.push(WindowMatcher::new_id(id_num, description));
        }
    }

    for pattern in &cli.title {
        let regex = if cli.case_sensitive {
            Regex::new(pattern)
        } else {
            RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
        };

        if let Ok(regex) = regex {
            let description = format!("Title pattern '{}'", pattern);
            matchers.push(WindowMatcher::new_title(regex, description));
        } else {
            eprintln!("Warning: Invalid title regex '{}'", pattern);
        }
    }

    for pattern in &cli.app_id {
        let regex = if cli.case_sensitive {
            Regex::new(pattern)
        } else {
            RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
        };

        if let Ok(regex) = regex {
            let description = format!("App-ID pattern '{}'", pattern);
            matchers.push(WindowMatcher::new_app_id(regex, description));
        } else {
            eprintln!("Warning: Invalid app-id regex '{}'", pattern);
        }
    }

    for pid_str in &cli.pid {
        if let Ok(pid_num) = pid_str.parse::<i32>() {
            let description = format!("PID '{}'", pid_str);
            matchers.push(WindowMatcher::new_pid(pid_num, description));
        } else {
            eprintln!("Warning: Invalid PID '{}'", pid_str);
        }
    }

    matchers
}

use std::collections::HashSet;

pub fn find_matching_windows<'a>(
    windows: &'a [Window],
    matchers: &'a [WindowMatcher],
) -> HashSet<u64> {
    let mut matched_window_ids = HashSet::new();

    for matcher in matchers {
        let matched: Vec<Window> = windows
            .iter()
            .filter(|w| matcher.matches(w))
            .cloned()
            .collect();

        if !matched.is_empty() {
            eprintln!(
                "{} matched {} window(s)",
                matcher.description(),
                matched.len()
            );
            for window in &matched {
                eprintln!(
                    "  - ID: {}, Title: {}, App-ID: {}, PID: {}",
                    window.id,
                    window.title.as_deref().unwrap_or("<none>"),
                    window.app_id.as_deref().unwrap_or("<none>"),
                    window.pid.map(|p| p.to_string()).unwrap_or_else(|| "<none>".to_string())
                );
            }
        } else {
            eprintln!("Warning: No windows matched {}", matcher.description());
        }

        for window in &matched {
            matched_window_ids.insert(window.id);
        }
    }

    matched_window_ids
}
