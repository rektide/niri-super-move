use anyhow::{Context, Result};
use niri_ipc::{socket::Socket, Action, Request, Response, Workspace};

pub fn get_workspaces(socket: &mut Socket) -> Result<Vec<Workspace>> {
    let reply = socket
        .send(Request::Workspaces)
        .context("Failed to request workspaces list")?;

    match reply {
        Ok(Response::Workspaces(workspaces)) => Ok(workspaces),
        Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
        Err(e) => anyhow::bail!("Error from niri: {}", e),
    }
}

pub fn bump_workspaces_down(socket: &mut Socket, verbose: bool) -> Result<()> {
    let workspaces = get_workspaces(socket)?;

    if verbose {
        eprintln!("Found {} workspace(s)", workspaces.len());
    }

    // Move workspaces in reverse order so the empty last workspace ends up at index 1
    for (_i, workspace) in workspaces.iter().enumerate().rev() {
        if workspace.idx == 0 {
            // Skip workspace at index 0 (if it exists) - we want to preserve index 0 as empty
            continue;
        }

        let new_index = (workspace.idx + 1) as usize;

        if verbose {
            eprintln!(
                "Moving workspace {} (id: {}) to index {}",
                workspace.idx, workspace.id, new_index
            );
        }

        let action = Action::MoveWorkspaceToIndex {
            index: new_index,
            reference: Some(niri_ipc::WorkspaceReferenceArg::Id(workspace.id)),
        };

        let reply = socket
            .send(Request::Action(action))
            .context("Failed to send move workspace action")?;

        match reply {
            Ok(Response::Handled) => {}
            Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
            Err(e) => anyhow::bail!("Error from niri: {}", e),
        }
    }

    if verbose {
        eprintln!("Workspace bump complete");
    }

    Ok(())
}
