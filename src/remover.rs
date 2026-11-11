// Module for deleting TODO comments from files

use anyhow::Error;
use log::debug;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

use crate::errors::TodoRError;
use crate::todo::TodoFile;

pub fn remove_todo_by_index(todo_file: &mut TodoFile, ind: usize) -> Result<(), Error> {
    assert!(ind < todo_file.todos.len());

    let todo_line = todo_file.todos[ind].line;

    debug!(
        "removing content in `{}` on line {}",
        todo_file.filepath.display(),
        todo_line
    );
    remove_line_in_place(&todo_file.filepath, todo_line)?;

    todo_file.todos.remove(ind);
    for todo in &mut todo_file.todos[ind..] {
        todo.line -= 1;
    }

    Ok(())
}

pub fn remove_todo_by_line(todo_file: &mut TodoFile, line: usize) -> Result<(), Error> {
    let del_index: usize;
    // Kind of annoyed there is no retain_mut() to make this easier...
    {
        let mut todos = todo_file
            .todos
            .iter_mut()
            .enumerate()
            .skip_while(|(_, t)| t.line < line);

        let (i, todo_to_check) = match todos.next() {
            Some((i, todo_to_check)) => (i, todo_to_check),
            None => return Err(TodoRError::TodoNotFound { line }.into()),
        };

        // line not found in TODOs
        if todo_to_check.line > line {
            return Err(TodoRError::TodoNotFound { line }.into());
        }

        del_index = i;

        debug!(
            "removing content in `{}` on line {}",
            todo_file.filepath.display(),
            line
        );
        remove_line_in_place(&todo_file.filepath, line)?;

        for (_, todo) in todos {
            todo.line -= 1;
        }
    }

    todo_file.todos.remove(del_index);

    Ok(())
}

/// Removes line `line_number` (1-based) from the file at `path`, editing the
/// file in place while streaming through it.
///
/// Editing the original file (rather than writing a new one and renaming it
/// over the original) keeps its permissions, owner, hard links, extended
/// attributes, and any symlinks pointing to it. Lines are raw bytes, so each
/// line keeps its own ending (`\n` or `\r\n`), and whether the file ends with
/// a newline is preserved.
///
/// The file is opened twice, with one handle reading and one writing. Lines
/// before the removed one are only read. Everything after it is then copied
/// back by the length of the removed line, and the file is truncated. Because
/// the file only shrinks, the write position always trails the read position,
/// so unread data is never overwritten. Memory use does not depend on the file
/// size. This is not atomic: if writing fails part way, the file can be left
/// partially rewritten.
fn remove_line_in_place(path: &Path, line_number: usize) -> Result<(), Error> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut writer = OpenOptions::new().write(true).open(path)?;

    let mut line = Vec::new();
    let mut line_start: u64 = 0;
    let mut prev_ending_len: u64 = 0;
    let mut curr_line = 0;

    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            // Line out of range: nothing to change.
            return Ok(());
        }
        curr_line += 1;

        if curr_line == line_number {
            break;
        }

        line_start += line.len() as u64;
        prev_ending_len = line_ending_len(&line);
    }

    let new_len = if line.ends_with(b"\n") {
        // Shift everything after the removed line back to where it started.
        writer.seek(SeekFrom::Start(line_start))?;
        let copied = io::copy(&mut reader, &mut writer)?;
        line_start + copied
    } else {
        // Removing the last line, which has no ending: the line before it
        // becomes the last line, so it should not have one either.
        line_start - prev_ending_len
    };

    drop(reader);
    writer.set_len(new_len)?;
    writer.sync_all()?;

    Ok(())
}

/// Length in bytes of the line ending at the end of `line`.
fn line_ending_len(line: &[u8]) -> u64 {
    if line.ends_with(b"\r\n") {
        2
    } else if line.ends_with(b"\n") {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Writes `orig_text` to a temp file, removes `todo_line`, and checks the
    /// file then contains `expected_out_text`.
    fn assert_copy(orig_text: &str, expected_out_text: &str, todo_line: usize) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.rs");
        fs::write(&file, orig_text).unwrap();

        remove_line_in_place(&file, todo_line).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), expected_out_text);
    }

    #[test]
    fn test_remove_line3() {
        let todo_line = 3;
        let orig_text = "code.run()
// regular comment
// item
// item2
other.stuff()
// another comment";

        let expected_out_text = "code.run()
// regular comment
// item2
other.stuff()
// another comment";

        assert_copy(orig_text, expected_out_text, todo_line);
    }

    #[test]
    fn test_remove_line1() {
        let todo_line = 1;
        let orig_text = "code.run()
// regular comment
// item
// item2
other.stuff()
// another comment";

        let expected_out_text = "// regular comment
// item
// item2
other.stuff()
// another comment";

        assert_copy(orig_text, expected_out_text, todo_line);
    }

    #[test]
    fn test_remove_line_last() {
        let todo_line = 6;
        let orig_text = "code.run()
// regular comment
// item
// item2
other.stuff()
// another comment";

        let expected_out_text = "code.run()
// regular comment
// item
// item2
other.stuff()";

        assert_copy(orig_text, expected_out_text, todo_line);
    }

    #[test]
    fn test_remove_line_out_of_bounds() {
        let todo_line = 8;
        let orig_text = "code.run()
// regular comment
// item
// item2
other.stuff()
// another comment";

        let expected_out_text = "code.run()
// regular comment
// item
// item2
other.stuff()
// another comment";

        assert_copy(orig_text, expected_out_text, todo_line);
    }

    #[test]
    fn test_keeps_trailing_newline() {
        assert_copy("a\n// item\nb\n", "a\nb\n", 2);
    }

    #[test]
    fn test_remove_last_line_with_trailing_newline() {
        assert_copy("a\nb\n// item\n", "a\nb\n", 3);
    }

    #[test]
    fn test_keeps_crlf_endings() {
        assert_copy("a\r\n// item\r\nb\r\n", "a\r\nb\r\n", 2);
    }

    #[test]
    fn test_remove_unterminated_last_line_crlf() {
        assert_copy("a\r\nb\r\n// item", "a\r\nb", 3);
    }

    #[test]
    fn test_keeps_mixed_endings() {
        assert_copy("a\r\n// item\nb\nc\r\n", "a\r\nb\nc\r\n", 2);
    }

    #[test]
    fn test_remove_only_line() {
        assert_copy("// item\n", "", 1);
        assert_copy("// item", "", 1);
    }

    #[test]
    fn test_empty_input() {
        assert_copy("", "", 1);
    }

    /// Lists the names of the entries in `dir`, sorted.
    fn dir_entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn test_in_place_leaves_no_extra_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("foo.rs");
        fs::write(&file, "a\n// item\nb\n").unwrap();

        remove_line_in_place(&file, 2).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "a\nb\n");
        assert_eq!(dir_entries(dir.path()), ["foo.rs"]);
    }

    #[test]
    fn test_in_place_keeps_existing_tmp_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("foo.rs");
        let tmp = dir.path().join("foo.tmp");
        fs::write(&file, "a\n// item\n").unwrap();
        fs::write(&tmp, "keep me").unwrap();

        remove_line_in_place(&file, 2).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "a\n");
        assert_eq!(fs::read_to_string(&tmp).unwrap(), "keep me");
    }

    #[test]
    fn test_in_place_missing_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        assert!(remove_line_in_place(&dir.path().join("missing.rs"), 1).is_err());
        assert!(dir_entries(dir.path()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn test_in_place_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("script.sh");
        fs::write(&file, "#!/bin/sh\n# item\necho hi\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();

        remove_line_in_place(&file, 2).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "#!/bin/sh\necho hi\n");
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[cfg(unix)]
    #[test]
    fn test_in_place_through_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("real.rs");
        let link = dir.path().join("link.rs");
        fs::write(&target, "a\n// item\n").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();

        remove_line_in_place(&link, 2).unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "a\n");
    }

    #[cfg(unix)]
    #[test]
    fn test_in_place_keeps_hard_links() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.rs");
        let other = dir.path().join("b.rs");
        fs::write(&file, "a\n// item\nb\n").unwrap();
        fs::hard_link(&file, &other).unwrap();

        remove_line_in_place(&file, 2).unwrap();

        assert_eq!(fs::read_to_string(&other).unwrap(), "a\nb\n");
    }

    #[test]
    fn test_in_place_unterminated_last_line() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.rs");
        fs::write(&file, "a\r\nb\r\n// item").unwrap();

        remove_line_in_place(&file, 3).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "a\r\nb");
    }

    #[test]
    fn test_in_place_line_out_of_range() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.rs");
        fs::write(&file, "a\nb\n").unwrap();

        remove_line_in_place(&file, 5).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "a\nb\n");
    }

    #[test]
    fn test_in_place_large_file() {
        // Much bigger than the read buffer, so reads and writes interleave.
        let lines: Vec<String> = (1..=200_000)
            .map(|i| format!("line {i} {}\n", "x".repeat(i % 50)))
            .collect();
        let orig = lines.concat();

        for remove in [1, 2, 99_999, 200_000] {
            let mut expected_lines = lines.clone();
            expected_lines.remove(remove - 1);
            assert_copy(&orig, &expected_lines.concat(), remove);
        }
    }
}
