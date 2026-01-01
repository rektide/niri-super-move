use anyhow::{Context, Result};
use niri_ipc::{socket::Socket, Request, Event};
use std::sync::mpsc::{channel, Sender, Receiver};
use std::thread::{self, JoinHandle};
use std::collections::HashSet;
use std::time::Duration;

pub fn launch_and_wait(command: &[String], timeout: Duration) -> Result<u64> {
    let (ready_tx, ready_rx): (Sender<()>, Receiver<()>) = channel();
    let (pid_tx, pid_rx): (Sender<i32>, Receiver<i32>) = channel();
    let (window_id_tx, window_id_rx): (Sender<Result<u64>>, Receiver<Result<u64>>) = channel();

    let _handle = spawn_listener(timeout, ready_tx, pid_rx, window_id_tx.clone())?;

    ready_rx.recv_timeout(timeout)
        .context("Event listener failed to start")?;

    let pid = spawn_detached_process(command)?;

    pid_tx.send(pid as i32)
        .context("Failed to send PID to event listener")?;

    let window_id_result = window_id_rx.recv_timeout(timeout)
        .map_err(|e| anyhow::anyhow!("Timeout waiting for window to appear: {}", e))?;

    Ok(window_id_result?)
}

fn spawn_listener(
    timeout: Duration,
    ready_tx: Sender<()>,
    pid_rx: Receiver<i32>,
    window_id_tx: Sender<Result<u64>>,
) -> Result<JoinHandle<()>> {
    let window_id_tx_clone = window_id_tx.clone();
    let handle = thread::spawn(move || {
        if let Err(e) = event_listener(timeout, ready_tx, pid_rx, window_id_tx) {
            let _ = window_id_tx_clone.send(Err(e));
        }
    });

    Ok(handle)
}

fn event_listener(
    timeout: Duration,
    ready_tx: Sender<()>,
    pid_rx: Receiver<i32>,
    window_id_tx: Sender<Result<u64>>,
) -> Result<()> {
    let mut socket = Socket::connect()
        .context("Failed to connect to niri IPC socket")?;

    let reply = socket.send(Request::EventStream)
        .context("Failed to request event stream")?;

    match reply {
        Ok(_) => {}
        Err(e) => return Err(anyhow::anyhow!("Error requesting event stream: {}", e)),
    }

    let mut initial_windows = HashSet::new();
    let mut read_event = socket.read_events();
    let start_time_capture = std::time::Instant::now();

    while start_time_capture.elapsed() < Duration::from_secs(5) {
        let event = match read_event() {
            Ok(e) => e,
            Err(_) => break,
        };

        match event {
            Event::WindowsChanged { windows } => {
                for window in windows {
                    initial_windows.insert(window.id);
                }
                break;
            }
            Event::WindowOpenedOrChanged { window } => {
                initial_windows.insert(window.id);
            }
            _ => {}
        }
    }

    ready_tx.send(())
        .context("Failed to send ready signal")?;

    let pid = pid_rx.recv_timeout(timeout)
        .context("Timeout waiting for PID")?;

    let start_time = std::time::Instant::now();

    loop {
        if start_time.elapsed() > timeout {
            window_id_tx.send(Err(anyhow::anyhow!("Timeout waiting for window to appear")))
                .context("Failed to send timeout error")?;
            return Ok(());
        }

        let event = match read_event() {
            Ok(e) => e,
            Err(e) => {
                window_id_tx.send(Err(anyhow::anyhow!("Failed to read event: {}", e)))
                    .context("Failed to send read error")?;
                return Ok(());
            }
        };

        match event {
            Event::WindowOpenedOrChanged { window } => {
                if window.pid == Some(pid) && !initial_windows.contains(&window.id) {
                    window_id_tx.send(Ok(window.id))
                        .context("Failed to send window ID")?;
                    return Ok(());
                }
            }
            _ => {}
        }
    }
}

fn spawn_detached_process(command: &[String]) -> Result<u32> {
    if command.is_empty() {
        anyhow::bail!("Command cannot be empty");
    }

    let mut cmd = std::process::Command::new(&command[0]);
    cmd.args(&command[1..]);

    let child = cmd.spawn()
        .context("Failed to spawn process")?;

    let pid = child.id();
    let _ = child;

    Ok(pid)
}
