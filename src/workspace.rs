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

pub fn find_last_workspace(socket: &mut Socket, verbose: bool) -> Result<Workspace> {
    let workspaces = get_workspaces(socket)?;

    if verbose {
        eprintln!("Found {} workspace(s)", workspaces.len());
        for workspace in &workspaces {
            eprintln!(
                "  - Index: {}, ID: {}, Name: {:?}, Output: {:?}",
                workspace.idx, workspace.id, workspace.name, workspace.output
            );
        }
    }

    let last_workspace = workspaces
        .iter()
        .max_by_key(|w| w.idx)
        .context("No workspaces found")?;

    if verbose {
        eprintln!("Using last workspace (index: {})", last_workspace.idx);
    }

    Ok(last_workspace.clone())
}

pub fn move_workspace_to_index(socket: &mut Socket, workspace_id: u64, index: usize, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!(
            "Moving workspace id {} to index {}",
            workspace_id, index
        );
    }

    let action = Action::MoveWorkspaceToIndex {
        index,
        reference: Some(niri_ipc::WorkspaceReferenceArg::Id(workspace_id)),
    };

    if verbose {
        eprintln!("Sending action: MoveWorkspaceToIndex {{ index: {}, reference: Id({}) }}", index, workspace_id);
    }

    let reply = socket
        .send(Request::Action(action))
        .context("Failed to send move workspace action")?;

    match reply {
        Ok(Response::Handled) => {
            if verbose {
                eprintln!("Action handled by niri");
            }
        }
        Ok(response) => anyhow::bail!("Unexpected response: {:?}", response),
        Err(e) => anyhow::bail!("Error from niri: {}", e),
    }

    if verbose {
        eprintln!("Workspace move complete");
    }

    Ok(())
}
