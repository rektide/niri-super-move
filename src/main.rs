use anyhow::{Context, Result};
use clap::Parser;
use niri_ipc::{socket::Socket, Action, Request, Response, WorkspaceReferenceArg, Window, Workspace};
use regex::Regex;
use std::collections::HashSet;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Cli {
    /// Target workspace (id, index, or name). If not provided, uses current workspace
    #[arg(value_name = "WORKSPACE")]
    workspace: Option<String>,

    /// Window ID to move (can be specified multiple times)
    #[arg(short = 'i', long, value_name = "ID")]
    id: Vec<String>,

    /// Window title regex pattern (can be specified multiple times)
    #[arg(short = 't', long, value_name = "PATTERN")]
    title: Vec<String>,

    /// App-ID regex pattern (can be specified multiple times)
    #[arg(short = 'a', long, value_name = "PATTERN")]
    app_id: Vec<String>,

    /// Don't follow focus after moving
    #[arg(short = 'f', long, default_value_t = false)]
    no_focus: bool,

    /// Verbose output
    #[arg(short = 'v', long, default_value_t = false)]
    verbose: bool,
}

enum MatcherType {
    Id(u64),
    Title(Regex),
    AppId(Regex),
}

struct Matcher {
    kind: MatcherType,
    description: String,
}

impl Matcher {
    fn new_id(id: u64, description: String) -> Self {
        Self {
            kind: MatcherType::Id(id),
            description,
        }
    }

    fn new_title(regex: Regex, description: String) -> Self {
        Self {
            kind: MatcherType::Title(regex),
            description,
        }
    }

    fn new_app_id(regex: Regex, description: String) -> Self {
        Self {
            kind: MatcherType::AppId(regex),
            description,
        }
    }

    fn matches(&self, window: &Window) -> bool {
        match &self.kind {
            MatcherType::Id(id) => window.id == *id,
            MatcherType::Title(regex) => {
                window
                    .title
                    .as_deref()
                    .map(|t| regex.is_match(t))
                    .unwrap_or(false)
            }
            MatcherType::AppId(regex) => {
                window
                    .app_id
                    .as_deref()
                    .map(|a| regex.is_match(a))
                    .unwrap_or(false)
            }
        }
    }

    fn description(&self) -> &str {
        &self.description
    }
}

fn build_matchers(cli: &Cli) -> Vec<Matcher> {
    let mut matchers = Vec::with_capacity(cli.id.len() + cli.title.len() + cli.app_id.len());

    for id_str in &cli.id {
        if let Ok(id_num) = id_str.parse::<u64>() {
            let description = format!("ID '{}'", id_str);
            matchers.push(Matcher::new_id(id_num, description));
        }
    }

    for pattern in &cli.title {
        if let Ok(regex) = Regex::new(pattern) {
            let description = format!("Title pattern '{}'", pattern);
            matchers.push(Matcher::new_title(regex, description));
        } else {
            eprintln!("Warning: Invalid title regex '{}'", pattern);
        }
    }

    for pattern in &cli.app_id {
        if let Ok(regex) = Regex::new(pattern) {
            let description = format!("App-ID pattern '{}'", pattern);
            matchers.push(Matcher::new_app_id(regex, description));
        } else {
            eprintln!("Warning: Invalid app-id regex '{}'", pattern);
        }
    }

    matchers
}

fn find_matching_windows<'a>(windows: &'a [Window], matchers: &'a [Matcher]) -> Vec<(&'a Matcher, Vec<Window>)> {
    matchers
        .iter()
        .map(|matcher| {
            let matched: Vec<Window> = windows
                .iter()
                .filter(|w| matcher.matches(w))
                .cloned()
                .collect();

            (matcher, matched)
        })
        .collect()
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let mut socket = Socket::connect().context("Failed to connect to niri IPC socket")?;

    let windows = get_windows(&mut socket, cli.verbose)?;

    let target_workspace = match &cli.workspace {
        Some(ws) => parse_workspace_arg(ws)?,
        None => {
            let focused_window = windows.iter().find(|w| w.is_focused);
            match focused_window {
                Some(window) => match window.workspace_id {
                    Some(id) => {
                        eprintln!("Using current workspace: {}", id);
                        WorkspaceReferenceArg::Id(id)
                    }
                    None => anyhow::bail!("Focused window has no workspace id"),
                },
                None => anyhow::bail!("No focused window found"),
            }
        }
    };

    let matchers = build_matchers(&cli);

    if matchers.is_empty() {
        anyhow::bail!("At least one matcher must be provided (--id, --title, or --app-id)");
    }

    let is_workspace_zero = matches!(target_workspace, WorkspaceReferenceArg::Index(0));

    if is_workspace_zero {
        eprintln!("Workspace 0 mode: moving all windows to next workspace, then matched windows to workspace 1");

        let workspaces = get_workspaces(&mut socket)?;
        let workspace_ids: Vec<u64> = workspaces.iter().map(|w| w.id).collect();

        for window in &windows {
            if let Some(current_workspace_id) = window.workspace_id {
                let current_index = workspace_ids
                    .iter()
                    .position(|&id| id == current_workspace_id)
                    .unwrap_or(0);

                let next_index = (current_index + 1) % workspace_ids.len();
                let next_workspace_id = workspace_ids[next_index];

                eprintln!(
                    "Moving window {} (ID: {}) from workspace {} to workspace {}",
                    window.title.as_deref().unwrap_or("<none>"),
                    window.id,
                    current_workspace_id,
                    next_workspace_id
                );
                move_window_to_workspace(
                    &mut socket,
                    window.id,
                    &WorkspaceReferenceArg::Id(next_workspace_id),
                    false,
                )?;
            }
        }

        eprintln!("Moving matched windows to workspace 1");
    }

    if matchers.is_empty() {
        anyhow::bail!("At least one matcher must be provided (--id, --title, or --app-id)");
    }

    let mut matched_window_ids = HashSet::new();

    let matching_results = find_matching_windows(&windows, &matchers);

    for (matcher, matched_windows) in matching_results {
        if matched_windows.is_empty() {
            if !is_workspace_zero {
                eprintln!("Warning: No windows matched {}", matcher.description());
            }
        } else {
            eprintln!(
                "{} matched {} window(s)",
                matcher.description(),
                matched_windows.len()
            );
            for window in &matched_windows {
                eprintln!(
                    "  - ID: {}, Title: {}, App-ID: {}",
                    window.id,
                    window.title.as_deref().unwrap_or("<none>"),
                    window.app_id.as_deref().unwrap_or("<none>")
                );
            }
        }
        for window in &matched_windows {
            matched_window_ids.insert(window.id);
        }
    }

    if matched_window_ids.is_empty() && !is_workspace_zero {
        anyhow::bail!("No windows matched any of the provided patterns");
    }

    let unique_count = matched_window_ids.len();

    if unique_count > 0 {
        let final_target = if is_workspace_zero {
            WorkspaceReferenceArg::Index(1)
        } else {
            target_workspace
        };

        eprintln!(
            "\nMoving {} unique window(s) to workspace '{:?}'",
            unique_count,
            final_target
        );

        for window_id in matched_window_ids {
            move_window_to_workspace(&mut socket, window_id, &final_target, !cli.no_focus)?;
        }

        eprintln!("Successfully moved {} window(s)", unique_count);
    } else if is_workspace_zero {
        eprintln!("No windows matched in workspace 0 mode (this is OK)");
    }

    Ok(())
}

fn get_windows(socket: &mut Socket, verbose: bool) -> Result<Vec<Window>> {
    let reply = socket
        .send(Request::Windows)
        .context("Failed to request windows list")?;

    match reply {
        Ok(Response::Windows(windows)) => {
            if verbose {
                eprintln!("All windows:");
                for window in &windows {
                    eprintln!(
                        "  - ID: {}, Title: {}, App-ID: {}",
                        window.id,
                        window.title.as_deref().unwrap_or("<none>"),
                        window.app_id.as_deref().unwrap_or("<none>")
                    );
                }
            }
            Ok(windows)
        }
        Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
        Err(e) => anyhow::bail!("Error from niri: {}", e),
    }
}

fn get_workspaces(socket: &mut Socket) -> Result<Vec<Workspace>> {
    let reply = socket
        .send(Request::Workspaces)
        .context("Failed to request workspaces list")?;

    match reply {
        Ok(Response::Workspaces(workspaces)) => Ok(workspaces),
        Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
        Err(e) => anyhow::bail!("Error from niri: {}", e),
    }
}

fn parse_workspace_arg(arg: &str) -> Result<WorkspaceReferenceArg> {
    if let Ok(index) = arg.parse::<i32>() {
        if let Ok(idx) = u8::try_from(index) {
            return Ok(WorkspaceReferenceArg::Index(idx));
        }
    }

    if let Ok(id) = arg.parse::<u64>() {
        return Ok(WorkspaceReferenceArg::Id(id));
    }

    Ok(WorkspaceReferenceArg::Name(arg.to_string()))
}

fn move_window_to_workspace(
    socket: &mut Socket,
    window_id: u64,
    workspace: &WorkspaceReferenceArg,
    focus: bool,
) -> Result<()> {
    let action = Action::MoveWindowToWorkspace {
        window_id: Some(window_id),
        reference: workspace.clone(),
        focus,
    };

    let reply = socket
        .send(Request::Action(action))
        .context("Failed to send move action")?;

    match reply {
        Ok(Response::Handled) => Ok(()),
        Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
        Err(e) => anyhow::bail!("Error from niri: {}", e),
    }
}
