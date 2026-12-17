mod common;

use std::io::Write;
use std::process::{Command, Output, Stdio};

use crate::common::{create_preeti_docx, create_temp_folder, docx, open_docx};

fn nyayapatra(args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nyayapatra"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    if let Some(s) = stdin {
        pipe.write_all(s.as_bytes()).unwrap();
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn text_from_argument() {
    assert_eq!(
        stdout(&nyayapatra(&["text", "--to", "unicode", "g]kfn\n"], None)),
        "नेपाल\n"
    );
    assert_eq!(
        stdout(&nyayapatra(&["text", "--to", "preeti", "नेपाल"], None)),
        "g]kfn\n"
    );
}

#[test]
fn text_from_stdin() {
    assert_eq!(
        stdout(&nyayapatra(&["text", "--to", "unicode"], Some("g]kfn"))),
        "नेपाल\n"
    );
    assert_eq!(
        stdout(&nyayapatra(&["text", "--to", "preeti"], Some("नेपाल"))),
        "g]kfn\n"
    );
}

#[test]
fn text_starting_with_hyphen() {
    assert_eq!(
        stdout(&nyayapatra(&["text", "--to", "unicode", "-gd"], None)),
        "(नम\n"
    );
    assert!(stdout(&nyayapatra(&["--help"], None)).contains("text"));
    assert!(stdout(&nyayapatra(&["text", "--to", "unicode", "-h"], None)).contains("Usage"));
}

#[test]
fn docx_round_trip_and_no_overwrite() {
    let dir = create_temp_folder("nyayapatra-cli-");
    let (inp, out) = (dir.join("in.docx"), dir.join("out.docx"));
    create_preeti_docx(&inp);
    let (i, o) = (inp.to_str().unwrap(), out.to_str().unwrap());

    let r = nyayapatra(&["docx", i, "-o", o, "--to", "unicode"], None);
    stdout(&r);
    let xml = open_docx(&out);
    assert!(xml.contains("नेपाल"), "{xml}");

    let before = std::fs::read(&inp).unwrap();
    let r = nyayapatra(&["docx", i, "-o", i, "--to", "unicode"], None);
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("must be different"));
    assert_eq!(std::fs::read(&inp).unwrap(), before);

    // Same file through a different spelling.
    let dotted = format!("{}/./in.docx", dir.display());
    let r = nyayapatra(&["docx", i, "-o", &dotted, "--to", "unicode"], None);
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("must be different"));

    // Missing input.
    let missing = dir.join("nope.docx");
    let r = nyayapatra(
        &[
            "docx",
            missing.to_str().unwrap(),
            "-o",
            o,
            "--to",
            "unicode",
        ],
        None,
    );
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("Failed to read"));

    // Not a docx: clear error, non-zero exit.
    std::fs::write(&inp, "plain").unwrap();
    let r = nyayapatra(&["docx", i, "-o", o, "--to", "preeti"], None);
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("Failed to convert"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn docx_output_keeps_symlink_and_mode() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = std::env::temp_dir().join(format!("nyayapatra-cli-unix-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let inp = dir.join("in.docx");
    create_preeti_docx(&inp);
    let (target, link) = (dir.join("target.docx"), dir.join("link.docx"));
    std::fs::write(&target, "stale").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
    symlink(&target, &link).unwrap();

    let r = nyayapatra(
        &[
            "docx",
            inp.to_str().unwrap(),
            "-o",
            link.to_str().unwrap(),
            "--to",
            "unicode",
        ],
        None,
    );
    stdout(&r);
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_ne!(std::fs::read(&target).unwrap(), b"stale");
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o600
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn docx_readonly_output_is_refused_and_unchanged() {
    let dir = create_temp_folder("nyayapatra-cli-readonly-");
    let (input, output) = (dir.join("input.docx"), dir.join("output.docx"));
    std::fs::write(
        &input,
        docx("<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p>"),
    )
    .unwrap();

    std::fs::write(&output, "keep me").unwrap();
    let mut perms = std::fs::metadata(&output).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&output, perms).unwrap();

    let r = nyayapatra(
        &[
            "docx",
            input.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "--to",
            "unicode",
        ],
        None,
    );
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("cannot write"));
    assert_eq!(std::fs::read(&output).unwrap(), b"keep me");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn docx_after_failed_conversion_existing_output_is_unchanged() {
    let dir = create_temp_folder("nyayapatra-cli-failed-");
    let (input, output) = (dir.join("input.docx"), dir.join("output.docx"));

    std::fs::write(&input, "plain").unwrap();
    std::fs::write(&output, "keep me").unwrap();

    let r = nyayapatra(
        &[
            "docx",
            input.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "--to",
            "unicode",
        ],
        None,
    );
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("Failed to convert"));
    assert_eq!(std::fs::read(&output).unwrap(), b"keep me");

    std::fs::remove_dir_all(&dir).unwrap();
}
