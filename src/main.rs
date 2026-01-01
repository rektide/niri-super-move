mod matchers;
mod window;
mod workspace;

use anyhow::{Context, Result};
use clap::Parser;
use matchers::{build_matchers, find_matching_windows, Cli};
use niri_ipc::{socket::Socket, WorkspaceReferenceArg};
use window::{get_windows, move_windows_to_workspace};
use workspace::bump_workspaces_down;

fn main() -> Result<()> {
    let cli = Cli::parse();

    let mut socket = Socket::connect().context("Failed to connect to niri IPC socket")?;

    let windows = get_windows(&mut socket, cli.verbose)?;

    let target_workspace = match &cli.workspace {
        Some(ws) => {
            if ws == "0" {
                WorkspaceReferenceArg::Index(0)
            } else {
                parse_workspace_arg(ws)?
            }
        }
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
        eprintln!("Workspace 0 mode: bumping workspaces down, then moving matched windows to workspace 1");
        bump_workspaces_down(&mut socket, cli.verbose)?;
    }

    let matched_window_ids = find_matching_windows(&windows, &matchers);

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

        move_windows_to_workspace(&mut socket, &matched_window_ids, &final_target, !cli.no_focus)?;

        eprintln!("Successfully moved {} window(s)", unique_count);
    } else if is_workspace_zero {
        eprintln!("No windows matched in workspace 0 mode (this is OK)");
    }

    Ok(())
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
