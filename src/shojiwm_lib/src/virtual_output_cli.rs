use crate::control_socket::LeaseOutput;
use std::{
    ffi::OsString,
    io::{self, ErrorKind, Read, Write},
    net::Shutdown,
    os::unix::{net::UnixStream, process::ExitStatusExt},
    process::{Child, Command, ExitCode},
    sync::atomic::{AtomicI32, Ordering},
    time::Duration,
};

const USAGE: &str = "--virtual-output NAME WIDTH HEIGHT REFRESH_MHZ [-- COMMAND ARG...]";
static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn interrupt(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::Relaxed);
}

fn parse(args: &[OsString]) -> Result<(LeaseOutput, &[OsString]), String> {
    let [name, width, height, refresh, rest @ ..] = args else {
        return Err(format!("expected {USAGE}"));
    };
    let [Some(name), Some(width), Some(height), Some(refresh)] =
        [name, width, height, refresh].map(|arg| arg.to_str())
    else {
        return Err("the output name and mode must be UTF-8".into());
    };
    let command = match rest {
        [] => rest,
        [separator, command @ ..] if separator == "--" && !command.is_empty() => command,
        _ => return Err(format!("expected {USAGE}")),
    };
    Ok((LeaseOutput::parse(name, width, height, refresh)?, command))
}

pub(crate) fn run(args: &[OsString]) -> Result<ExitCode, String> {
    let (output, command) = parse(args)?;
    for signal in [libc::SIGINT, libc::SIGTERM] {
        // The handler only records the signal. The client owns the child and socket.
        let previous =
            unsafe { libc::signal(signal, interrupt as *const () as libc::sighandler_t) };
        if previous == libc::SIG_ERR {
            return Err(io::Error::last_os_error().to_string());
        }
    }

    let socket = output.connect()?;
    let result = match interruption_status() {
        Some(status) => Ok(status),
        None => run_with_socket(&socket, &output.name, command),
    };
    // The compositor queues removal before it closes its side of the socket.
    if socket.shutdown(Shutdown::Write).is_ok()
        && socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .is_ok()
    {
        let _ = (&socket).read(&mut [0]);
    }
    result.map(ExitCode::from)
}

fn run_with_socket(socket: &UnixStream, output: &str, command: &[OsString]) -> Result<u8, String> {
    socket
        .set_read_timeout(Some(Duration::from_millis(100)))
        .map_err(|error| error.to_string())?;
    let mut child = if let Some((program, args)) = command.split_first() {
        Some(
            Command::new(program)
                .args(args)
                .env("SHOJIWM_OUTPUT", output)
                .spawn()
                .map_err(|error| format!("cannot start {:?}: {error}", program))?,
        )
    } else {
        let mut stdout = io::stdout().lock();
        writeln!(stdout, "Ready: {output}")
            .and_then(|()| stdout.flush())
            .map_err(|error| error.to_string())?;
        None
    };

    let result = wait(socket, child.as_mut());
    if let Some(child) = child.as_mut()
        && !matches!(child.try_wait(), Ok(Some(_)))
    {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn wait(mut socket: &UnixStream, mut child: Option<&mut Child>) -> Result<u8, String> {
    loop {
        if let Some(status) = interruption_status() {
            return Ok(status);
        }
        if let Some(child) = child.as_mut()
            && let Some(status) = child.try_wait().map_err(|error| error.to_string())?
        {
            return Ok(status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
                as u8);
        }
        match socket.read(&mut [0]) {
            Ok(0) => return Err("the compositor closed the output lease".into()),
            Ok(_) => return Err("unexpected data from the compositor".into()),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
}

fn interruption_status() -> Option<u8> {
    let signal = SIGNAL.load(Ordering::Relaxed);
    (signal != 0).then_some((128 + signal) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mode_and_keeps_command_arguments() {
        let args = ["VIRTUAL-1", "1920", "1080", "60000", "--", "sh", "--help"].map(OsString::from);
        let (output, command) = parse(&args).unwrap();
        assert_eq!(output.name, "VIRTUAL-1");
        assert_eq!(command, &args[5..]);
        assert!(parse(&args[..5]).is_err());
        assert!(parse(&args[..3]).is_err());
    }

    #[test]
    fn passes_output_and_exit_status_to_the_child() {
        let (client, _server) = UnixStream::pair().unwrap();
        let command = [
            "sh",
            "-c",
            "test \"$SHOJIWM_OUTPUT\" = VIRTUAL-1 && exit 42",
        ]
        .map(OsString::from);
        assert_eq!(run_with_socket(&client, "VIRTUAL-1", &command), Ok(42));
    }

    #[test]
    fn compositor_disconnect_ends_a_running_command() {
        let (client, server) = UnixStream::pair().unwrap();
        drop(server);
        let command = ["sleep", "60"].map(OsString::from);
        assert_eq!(
            run_with_socket(&client, "VIRTUAL-1", &command),
            Err("the compositor closed the output lease".into())
        );
    }
}
