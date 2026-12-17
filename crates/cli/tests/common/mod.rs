use std::{
    fs::File,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

// Minimal docx, as in crates/core/tests/docx.rs.
pub(crate) fn docx(body: &str) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let doc = format!(
        "<?xml version=\"1.0\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}</w:body></w:document>"
    );
    for (name, data) in [
        ("[Content_Types].xml", "<Types/>"),
        ("word/document.xml", doc.as_str()),
    ] {
        z.start_file(name, SimpleFileOptions::default()).unwrap();
        z.write_all(data.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

pub(crate) fn create_temp_folder(folder_prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{folder_prefix}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(crate) fn create_preeti_docx(path: &Path) {
    std::fs::write(
        path,
        docx("<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p>"),
    )
    .unwrap();
}

pub(crate) fn open_docx(path: &Path) -> String {
    let mut xml = String::new();
    ZipArchive::new(File::open(&path).unwrap())
        .unwrap()
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}
