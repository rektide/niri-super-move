use anyhow::{Context, Result};
use clap::Parser;
use niri_ipc::{socket::Socket, Action, Request, Response, WorkspaceReferenceArg};
use regex::Regex;
use std::collections::HashSet;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Cli {
    /// Target workspace (id, index, or name)
    #[arg(value_name = "WORKSPACE", required = true)]
    workspace: String,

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
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let mut socket = Socket::connect().context("Failed to connect to niri IPC socket")?;

    let windows = get_windows(&mut socket)?;

    let target_workspace = parse_workspace_arg(&cli.workspace)?;

    let mut matched_window_ids = HashSet::new();

    for id in &cli.id {
        if let Ok(id_num) = id.parse::<u64>() {
            if let Some(window) = windows.iter().find(|w| w.id == id_num) {
                matched_window_ids.insert(window.id);
                eprintln!(
                    "ID '{}' matched window: ID={}, Title={}, App-ID={}",
                    id,
                    window.id,
                    window.title.as_deref().unwrap_or("<none>"),
                    window.app_id.as_deref().unwrap_or("<none>")
                );
            } else {
                eprintln!("Warning: No window found with ID '{}'", id);
            }
        } else {
            eprintln!("Warning: Invalid window ID '{}'", id);
        }
    }

    for pattern in &cli.title {
        let matched = match_windows_by_title(&windows, pattern);
        if matched.is_empty() {
            eprintln!("Warning: No windows matched title pattern '{}'", pattern);
        } else {
            eprintln!(
                "Title pattern '{}' matched {} window(s)",
                pattern,
                matched.len()
            );
            for window in &matched {
                eprintln!(
                    "  - ID: {}, Title: {}, App-ID: {}",
                    window.id,
                    window.title.as_deref().unwrap_or("<none>"),
                    window.app_id.as_deref().unwrap_or("<none>")
                );
            }
        }
        for window in matched {
            matched_window_ids.insert(window.id);
        }
    }

    for pattern in &cli.app_id {
        let matched = match_windows_by_app_id(&windows, pattern);
        if matched.is_empty() {
            eprintln!("Warning: No windows matched app-id pattern '{}'", pattern);
        } else {
            eprintln!(
                "App-ID pattern '{}' matched {} window(s)",
                pattern,
                matched.len()
            );
            for window in &matched {
                eprintln!(
                    "  - ID: {}, Title: {}, App-ID: {}",
                    window.id,
                    window.title.as_deref().unwrap_or("<none>"),
                    window.app_id.as_deref().unwrap_or("<none>")
                );
            }
        }
        for window in matched {
            matched_window_ids.insert(window.id);
        }
    }

    if matched_window_ids.is_empty() {
        anyhow::bail!("No windows matched any of the provided patterns");
    }

    let unique_count = matched_window_ids.len();

    eprintln!(
        "\nMoving {} unique window(s) to workspace '{:?}'",
        unique_count,
        target_workspace
    );

    for window_id in matched_window_ids {
        move_window_to_workspace(&mut socket, window_id, &target_workspace, !cli.no_focus)?;
    }

    eprintln!("Successfully moved {} window(s)", unique_count);

    Ok(())
}

fn get_windows(socket: &mut Socket) -> Result<Vec<niri_ipc::Window>> {
    let reply = socket
        .send(Request::Windows)
        .context("Failed to request windows list")?;

    match reply {
        Ok(Response::Windows(windows)) => Ok(windows),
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

fn match_windows_by_title(windows: &[niri_ipc::Window], pattern: &str) -> Vec<niri_ipc::Window> {
    let regex = match Regex::new(pattern) {
        Ok(re) => re,
        Err(e) => {
            eprintln!("Warning: Invalid title regex '{}': {}", pattern, e);
            return Vec::new();
        }
    };

    windows
        .iter()
        .filter(|w| {
            w.title
                .as_ref()
                .map(|t| regex.is_match(t))
                .unwrap_or(false)
        })
        .cloned()
        .collect()
}

fn match_windows_by_app_id(windows: &[niri_ipc::Window], pattern: &str) -> Vec<niri_ipc::Window> {
    let regex = match Regex::new(pattern) {
        Ok(re) => re,
        Err(e) => {
            eprintln!("Warning: Invalid app-id regex '{}': {}", pattern, e);
            return Vec::new();
        }
    };

    windows
        .iter()
        .filter(|w| {
            w.app_id
                .as_ref()
                .map(|a| regex.is_match(a))
                .unwrap_or(false)
        })
        .cloned()
        .collect()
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
