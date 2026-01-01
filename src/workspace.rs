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

    // Find the workspace with the highest index
    let last_workspace = workspaces
        .iter()
        .max_by_key(|w| w.idx)
        .context("No workspaces found")?;

    if verbose {
        eprintln!(
            "Moving last workspace (index: {}, id: {}) to index 1",
            last_workspace.idx, last_workspace.id
        );
    }

    let action = Action::MoveWorkspaceToIndex {
        index: 1,
        reference: Some(niri_ipc::WorkspaceReferenceArg::Id(last_workspace.id)),
    };

    let reply = socket
        .send(Request::Action(action))
        .context("Failed to send move workspace action")?;

    match reply {
        Ok(Response::Handled) => {}
        Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
        Err(e) => anyhow::bail!("Error from niri: {}", e),
    }

    if verbose {
        eprintln!("Workspace bump complete");
    }

    Ok(())
}
