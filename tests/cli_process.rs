//! Launches the built executable as a separate process.

use std::io::Write;
use std::process::{Command, Stdio};

fn launch(args: &[&str], input: &str) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_trysac-rust-prefix-cache-estimator"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn the_executable_reports_an_estimate() {
    let input = "{\"id\":\"a\",\"text\":\"Date: 2024-05-01. hello\"}\n{\"id\":\"b\",\"text\":\"Date: 2024-05-02. hello\"}\n";
    let (code, out, _) = launch(&["--block-size", "4"], input);
    assert_eq!(code, 0);
    assert!(out.contains("12 reusable"), "{out}");
    assert!(out.contains("Date at unit 6"), "{out}");
}

#[test]
fn the_executable_exit_codes() {
    let (code, _, err) = launch(&[], "nope\n");
    assert_eq!(code, 1);
    assert!(err.contains("line 1"));
    let (code, _, _) = launch(&["--capacity-blocks", "0"], "");
    assert_eq!(code, 2);
    let (code, _, _) = launch(&["--nope"], "");
    assert_eq!(code, 2);
}
