mod launch_coordinator;
mod matchers;
mod window;
mod workspace;

use anyhow::{Context, Result};
use clap::Parser;
use matchers::{build_matchers, find_matching_windows, Cli};
use niri_ipc::{socket::Socket, WorkspaceReferenceArg};
use window::{get_windows, move_windows_to_workspace};
use workspace::{find_last_workspace, move_workspace_to_index};
use std::time::Duration;
use std::collections::HashSet;
use std::vec;

fn get_target_workspace(cli: &Cli, windows: &[niri_ipc::Window]) -> Result<WorkspaceReferenceArg> {
    if cli.workspace.is_none() {
        let focused_window = windows.iter().find(|w| w.is_focused);
        match focused_window {
            Some(window) => match window.workspace_id {
                Some(id) => {
                    eprintln!("Using current workspace: {}", id);
                    Ok(WorkspaceReferenceArg::Id(id))
                }
                None => anyhow::bail!("Focused window has no workspace id"),
            },
            None => anyhow::bail!("No focused window found"),
        }
    } else {
        match &cli.workspace {
            Some(ws) => {
                if ws == "0" {
                    Ok(WorkspaceReferenceArg::Index(0))
                } else {
                    parse_workspace_arg(ws)
                }
            }
            None => anyhow::bail!("Must specify workspace"),
        }
    }
}

fn get_matched_window_ids(cli: &Cli, windows: &[niri_ipc::Window]) -> Result<HashSet<u64>> {
    if let Some(command) = &cli.command {
        eprintln!("Command mode: launching {:?} and waiting for window", command);

        let timeout = Duration::from_secs(cli.timeout.unwrap_or(10));
        let window_id = launch_coordinator::launch_and_wait(command, timeout)
            .context("Failed to launch and wait for window")?;

        eprintln!("Found window ID: {}", window_id);

        Ok(HashSet::from([window_id]))
    } else if cli.current {
        eprintln!("Current mode: matching focused window");

        let focused_window = windows.iter().find(|w| w.is_focused);
        match focused_window {
            Some(window) => {
                eprintln!("Matched focused window: ID {}", window.id);
                Ok(HashSet::from([window.id]))
            }
            None => anyhow::bail!("No focused window found"),
        }
    } else if cli.id.is_empty() && cli.title.is_empty() && cli.app_id.is_empty() && cli.pid.is_empty() {
        eprintln!("No matchers provided, launching default terminal: x-terminal-emulator");

        let implicit_command = vec!["x-terminal-emulator".to_string()];

        let timeout = Duration::from_secs(cli.timeout.unwrap_or(10));
        let window_id = launch_coordinator::launch_and_wait(&implicit_command, timeout)
            .context("Failed to launch and wait for window")?;

        eprintln!("Found window ID: {}", window_id);

        Ok(HashSet::from([window_id]))
    } else {
        Ok(find_matching_windows(windows, &build_matchers(cli)))
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let mut socket = Socket::connect().context("Failed to connect to niri IPC socket")?;

    let windows = get_windows(&mut socket, cli.verbose)?;

    let matched_window_ids = get_matched_window_ids(&cli, &windows)?;

    let target_workspace = get_target_workspace(&cli, &windows)?;

    let is_workspace_zero = matches!(target_workspace, WorkspaceReferenceArg::Index(0));

    if matched_window_ids.is_empty() && !is_workspace_zero {
        anyhow::bail!("No windows matched any of the provided patterns");
    }

    let unique_count = matched_window_ids.len();

    if unique_count > 0 {
        let final_target = if is_workspace_zero {
            let workspace = find_last_workspace(&mut socket, cli.verbose)?;
            let target_index = workspace.idx;

            eprintln!(
                "\nMoving {} unique window(s) to workspace index {} (id: {})",
                unique_count,
                target_index,
                workspace.id
            );

            move_windows_to_workspace(
                &mut socket,
                &matched_window_ids,
                &WorkspaceReferenceArg::Id(workspace.id),
                !cli.no_focus,
            )?;

            eprintln!("Successfully moved {} window(s) to workspace {}", unique_count, target_index);

            eprintln!("Moving workspace {} to index 1", target_index);
            move_workspace_to_index(&mut socket, workspace.id, 1, cli.verbose)?;

            WorkspaceReferenceArg::Index(1)
        } else {
            target_workspace
        };

        if !is_workspace_zero {
            eprintln!(
                "\nMoving {} unique window(s) to workspace '{:?}'",
                unique_count,
                final_target
            );

            move_windows_to_workspace(&mut socket, &matched_window_ids, &final_target, !cli.no_focus)?;

            eprintln!("Successfully moved {} window(s)", unique_count);
        }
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
