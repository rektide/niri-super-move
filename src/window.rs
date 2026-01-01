use anyhow::{Context, Result};
use niri_ipc::{socket::Socket, Action, Request, Response, Window};
use std::collections::HashSet;

pub fn get_windows(socket: &mut Socket, verbose: bool) -> Result<Vec<Window>> {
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

pub fn move_windows_to_workspace(
    socket: &mut Socket,
    window_ids: &HashSet<u64>,
    workspace: &WorkspaceReferenceArg,
    focus: bool,
) -> Result<()> {
    for window_id in window_ids {
        move_window_to_workspace(socket, *window_id, workspace, focus)?;
    }
    Ok(())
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

use niri_ipc::WorkspaceReferenceArg;
