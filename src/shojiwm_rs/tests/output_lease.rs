mod common;

use std::{
    ffi::OsStr,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
    time::{Duration, Instant},
};

use shojiwm_lib::{control_socket, headless_output::RuntimeHeadlessOutputRequest};

fn dispatch_until(session: &mut common::Session, mut ready: impl FnMut(&common::Session) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready(session) {
        assert!(Instant::now() < deadline, "control socket did not finish");
        session
            .event_loop
            .dispatch(Some(Duration::from_millis(10)), &mut session.state)
            .unwrap();
    }
}

fn exchange(session: &mut common::Session, path: &Path, command: &str) -> (UnixStream, String) {
    let mut stream = UnixStream::connect(path).unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(command.as_bytes()).unwrap();
    stream.set_nonblocking(true).unwrap();
    let mut reader = BufReader::new(&stream);
    let mut reply = String::new();
    dispatch_until(session, |_| match reader.read_line(&mut reply) {
        Ok(0) => panic!("control socket closed without a reply"),
        Ok(_) => reply.ends_with('\n'),
        Err(error) if error.kind() == ErrorKind::WouldBlock => false,
        Err(error) => panic!("control socket read failed: {error}"),
    });
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    (stream, reply)
}

#[test]
fn a_connection_releases_only_the_output_it_created() {
    let mut session = common::Session::new(|| {});
    let display = OsStr::new("output-lease-test");
    let _socket = control_socket::start(&session.event_loop.handle(), display).unwrap();
    let path = control_socket::socket_path(display).unwrap();

    for (command, expected) in [
        ("lease-output TEST-1 800 600 75000\n", "exists already"),
        (
            "lease-output BAD/NAME 800 600 75000\n",
            "invalid output name",
        ),
        ("lease-output INVALID 16385 600 75000\n", "pixels wide"),
        ("lease-output INVALID 800 600 0\n", "refresh must be"),
        ("lease-output INVALID 800 600 1000001\n", "refresh must be"),
        (
            "lease-output INVALID 800 600 99999999999\n",
            "invalid output refresh",
        ),
        (
            "lease-output INVALID 800 600 75000 extra\n",
            "expected lease-output",
        ),
    ] {
        let (_, reply) = exchange(&mut session, &path, command);
        assert!(
            reply.starts_with("error: ") && reply.contains(expected),
            "{reply}"
        );
    }
    assert_eq!(session.state.space.outputs().count(), 1);

    let (lease, reply) = exchange(&mut session, &path, "lease-output STREAM 800 600 75000\n");
    assert_eq!(reply, "ok\n");
    let output = session
        .state
        .space
        .outputs()
        .find(|output| output.name() == "STREAM")
        .unwrap()
        .clone();
    let mode = output.current_mode().unwrap();
    assert_eq!(mode.size, (800, 600).into());
    assert_eq!(mode.refresh, 75_000);
    session
        .state
        .resize_headless_output("STREAM", 1280, 720)
        .unwrap();
    assert_eq!(output.current_mode().unwrap().refresh, 75_000);

    let (_, reply) = exchange(&mut session, &path, "lease-output STREAM 800 600 75000\n");
    assert!(
        reply.starts_with("error: ") && reply.contains("exists already"),
        "{reply}"
    );
    let (second_lease, reply) = exchange(&mut session, &path, "lease-output OTHER 800 600 60000\n");
    assert_eq!(reply, "ok\n");
    lease.shutdown(Shutdown::Write).unwrap();
    assert_eq!((&lease).read(&mut [0]).unwrap(), 0);
    let (lease, reply) = exchange(&mut session, &path, "lease-output STREAM 800 600 75000\n");
    assert_eq!(reply, "ok\n");
    drop(lease);
    dispatch_until(&mut session, |session| {
        session.state.headless_output_index("STREAM").is_none()
    });
    assert!(session.state.headless_output_index("OTHER").is_some());

    let original = session
        .state
        .space
        .outputs()
        .find(|output| output.name() == "OTHER")
        .unwrap()
        .clone();
    session.state.remove_headless_output("OTHER").unwrap();
    session
        .state
        .apply_runtime_headless_output_request(RuntimeHeadlessOutputRequest::Create {
            name: "OTHER".into(),
            width: 640,
            height: 480,
            scale: None,
            refresh: Some(90_000),
        });
    (&second_lease).write_all(b"!").unwrap();
    assert_eq!((&second_lease).read(&mut [0]).unwrap(), 0);
    // The worker has queued cleanup before closing its socket. A reply
    // from the event loop on a fresh connection confirms it ran.
    let (_, reply) = exchange(&mut session, &path, "screencast-max-fps\n");
    assert!(reply.starts_with("max-fps "));
    assert_eq!(session.state.space.outputs().count(), 2);
    let replacement = session
        .state
        .space
        .outputs()
        .find(|output| output.name() == "OTHER")
        .unwrap();
    assert_ne!(&original, replacement);
    assert_eq!(replacement.current_mode().unwrap().size, (640, 480).into());
    assert_eq!(replacement.current_mode().unwrap().refresh, 90_000);
    let replacement = replacement.clone();
    session
        .state
        .apply_runtime_headless_output_request(RuntimeHeadlessOutputRequest::Resize {
            name: "OTHER".into(),
            width: 640,
            height: 480,
            refresh: Some(59_940),
        });
    assert_eq!(replacement.current_mode().unwrap().refresh, 59_940);
}
