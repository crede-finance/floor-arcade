//! A terminal hangup must interrupt the real input backend in the arcade.
#![cfg(target_os = "macos")]

#[test]
fn terminal_shutdown() {
    let status = std::process::Command::new("python3")
        .args([
            "tests/terminal.py",
            env!("CARGO_BIN_EXE_wick-shift"),
            env!("CARGO_BIN_EXE_last-bid"),
        ])
        .status()
        .expect("macOS terminal tests require Python 3");
    assert!(status.success(), "terminal shutdown tests failed");
}
