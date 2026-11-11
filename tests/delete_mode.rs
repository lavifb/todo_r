// Tests for interactive delete mode (`todor -d`).
//
// Delete mode uses `dialoguer` menus, which need a real terminal, so these
// tests drive `todor` through a pseudo-terminal. They run on Unix only.
#![cfg(unix)]

use expectrl::process::unix::WaitStatus;
use expectrl::session::OsSession;
use expectrl::{Eof, Expect, Session};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const ENTER: &str = "\r";
const DOWN: &str = "\x1b[B";

// The fixture uses NOTE/HACK rather than default tags like TODO so that the
// `walk*` integration tests, which scan the `tests/` folder, don't pick it up.
const SOURCE: &str = "fn main() {
    // NOTE: first item
    let x = 1;
    // HACK: second item
}
";

/// Writes `a.rs` into a fresh temp directory and starts delete mode on it.
fn spawn_delete_mode() -> (tempfile::TempDir, OsSession) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), SOURCE).unwrap();

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_todor"));
    cmd.current_dir(dir.path())
        .args(["--no-style", "-d", "a.rs", "-T", "note", "hack"]);

    let mut session = Session::spawn(cmd).unwrap();
    session.set_expect_timeout(Some(Duration::from_secs(10)));
    (dir, session)
}

fn read_source(dir: &Path) -> String {
    fs::read_to_string(dir.join("a.rs")).unwrap()
}

/// Waits for todor to exit and asserts it exited successfully.
fn assert_exits_ok(mut session: OsSession) {
    session.expect(Eof).unwrap();
    let status = session.get_process_mut().wait().unwrap();
    assert!(
        matches!(status, WaitStatus::Exited(_, 0)),
        "unexpected exit status: {status:?}"
    );
}

#[test]
fn delete_selected_todo() {
    let (dir, mut p) = spawn_delete_mode();

    // Pick the file, then the first TODO in it.
    p.expect("Pick a file to delete comment").unwrap();
    p.expect("QUIT").unwrap();
    p.send(ENTER).unwrap();
    p.expect("BACK").unwrap();
    p.send(ENTER).unwrap();
    p.expect("Comment removed").unwrap();

    // Back at the file menu: a.rs still has a TODO, so QUIT is second.
    p.expect("QUIT").unwrap();
    p.send(DOWN).unwrap();
    p.send(ENTER).unwrap();
    assert_exits_ok(p);

    assert_eq!(
        read_source(dir.path()),
        "fn main() {
    let x = 1;
    // HACK: second item
}
"
    );
}

#[test]
fn delete_second_todo() {
    let (dir, mut p) = spawn_delete_mode();

    p.expect("QUIT").unwrap();
    p.send(ENTER).unwrap();
    p.expect("BACK").unwrap();
    p.send(DOWN).unwrap();
    p.send(ENTER).unwrap();
    p.expect("Comment removed").unwrap();

    p.expect("QUIT").unwrap();
    p.send(DOWN).unwrap();
    p.send(ENTER).unwrap();
    assert_exits_ok(p);

    assert_eq!(
        read_source(dir.path()),
        "fn main() {
    // NOTE: first item
    let x = 1;
}
"
    );
}

#[test]
fn back_then_quit_leaves_file_unchanged() {
    let (dir, mut p) = spawn_delete_mode();

    p.expect("QUIT").unwrap();
    p.send(ENTER).unwrap();

    // Choose BACK (after the two TODOs) to return to the file menu.
    p.expect("BACK").unwrap();
    p.send(DOWN).unwrap();
    p.send(DOWN).unwrap();
    p.send(ENTER).unwrap();

    p.expect("Pick a file to delete comment").unwrap();
    p.expect("QUIT").unwrap();
    p.send(DOWN).unwrap();
    p.send(ENTER).unwrap();
    assert_exits_ok(p);

    assert_eq!(read_source(dir.path()), SOURCE);
}

#[test]
fn quit_immediately_leaves_file_unchanged() {
    let (dir, mut p) = spawn_delete_mode();

    p.expect("QUIT").unwrap();
    p.send(DOWN).unwrap();
    p.send(ENTER).unwrap();
    assert_exits_ok(p);

    assert_eq!(read_source(dir.path()), SOURCE);
}
