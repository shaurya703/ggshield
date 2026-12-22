//! Ctrl-C during a command that keeps files in a temporary directory.

#![cfg(unix)]

use std::fs::{Permissions, read_dir, set_permissions, write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use tempfile::tempdir;

/// GIVEN `secret scan docker` that waits for docker, or for an API that never answers
/// WHEN Ctrl-C is pressed
/// THEN the command ends at once with exit code 1, and the temporary directory with the
/// image is removed.
#[test]
fn ctrl_c_ends_a_docker_scan_and_removes_the_image() {
    // Accepts connections, as the system does it, and never answers.
    let api = TcpListener::bind("127.0.0.1:0").expect("bind");
    let api_url = format!("http://{}", api.local_addr().expect("address"));
    for script in ["echo image > \"$4\"; exec sleep 30", "echo image > \"$4\""] {
        let sandbox = tempdir().expect("tempdir");
        let temporary = tempdir().expect("tempdir");
        let docker = sandbox.path().join("docker");
        write(&docker, format!("#!/bin/sh\n{script}\n")).expect("write");
        set_permissions(&docker, Permissions::from_mode(0o755)).expect("chmod");
        let mut child = Command::new(env!("CARGO_BIN_EXE_ggshield"))
            .args(["secret", "scan", "docker", "app"])
            .current_dir(sandbox.path())
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", sandbox.path().display()),
            )
            .env("HOME", sandbox.path())
            .env("TMPDIR", temporary.path())
            .env("GG_CONFIG_DIR", sandbox.path())
            .env("GG_CACHE_DIR", sandbox.path().join("cache"))
            .env("GITGUARDIAN_API_URL", &api_url)
            .env("GITGUARDIAN_API_KEY", "test")
            .env("GITGUARDIAN_DONT_LOAD_ENV", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn");
        let is_empty = || {
            let mut entries = read_dir(temporary.path()).expect("read");
            entries.next().is_none()
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while is_empty() && Instant::now() < deadline {
            sleep(Duration::from_millis(20));
        }
        // Lets the second script end, so that the command waits for the API.
        sleep(Duration::from_millis(500));
        assert!(child.try_wait().expect("wait").is_none(), "still running");

        let pressed = Instant::now();
        let interrupted = Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .expect("kill");
        assert!(interrupted.success());
        let status = child.wait().expect("wait");

        assert_eq!(status.code(), Some(1));
        assert!(pressed.elapsed() < Duration::from_secs(5));
        assert!(is_empty(), "the temporary directory is left");
    }
}
