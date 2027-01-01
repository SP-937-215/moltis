//! The helper is a separate binary. These tests run that binary, not a stub.

use std::{fs, process::Command};

fn assemble_pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for obj in objects {
        offsets.push(out.len());
        out.extend_from_slice(obj);
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn pdf_obj(number: u32, body: &str) -> Vec<u8> {
    format!("{number} 0 obj\n{body}\nendobj\n").into_bytes()
}

fn pdf_stream(number: u32, data: &str) -> Vec<u8> {
    format!(
        "{number} 0 obj\n<< /Length {} >>\nstream\n{data}\nendstream\nendobj\n",
        data.len()
    )
    .into_bytes()
}

fn pdf_missing_unicode_map() -> Vec<u8> {
    assemble_pdf(&[
        pdf_obj(1, "<< /Type /Catalog /Pages 2 0 R >>"),
        pdf_obj(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        pdf_obj(
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        pdf_stream(4, "BT /F1 12 Tf (B) Tj ET"),
        pdf_obj(
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /CustomBank /ToUnicode 6 0 R /FirstChar 66 /LastChar 66 /Widths [600] >>",
        ),
        pdf_stream(6, "1 beginbfchar\n<41> <0041>\nendbfchar"),
    ])
}

fn hello_pdf() -> Vec<u8> {
    assemble_pdf(&[
        pdf_obj(1, "<< /Type /Catalog /Pages 2 0 R >>"),
        pdf_obj(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        pdf_obj(
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        pdf_stream(4, "BT /F1 12 Tf (Hello PDF) Tj ET"),
        pdf_obj(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ])
}

fn helper_bin() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_moltis_pdf_preview") {
        return std::path::PathBuf::from(path);
    }
    let exe = std::env::current_exe().expect("test exe");
    let mut dir = exe.parent().expect("deps dir").to_path_buf();
    for _ in 0..4 {
        let candidate = dir.join("moltis-pdf-preview");
        if candidate.is_file() {
            return candidate;
        }
        if !dir.pop() {
            break;
        }
    }
    panic!("moltis-pdf-preview was not built next to the test binary");
}

fn run_helper(bytes: &[u8]) -> std::process::Output {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("doc.pdf");
    fs::write(&path, bytes).expect("write pdf");
    Command::new(helper_bin())
        .arg(&path)
        .output()
        .expect("spawn helper")
}

#[test]
fn helper_rejects_a_font_with_no_unicode_map_or_encoding() {
    let output = run_helper(&pdf_missing_unicode_map());
    assert!(
        !output.status.success(),
        "helper should fail closed, status {:?}",
        output.status
    );
}

#[test]
fn helper_prints_text_from_a_standard_font() {
    let output = run_helper(&hello_pdf());
    assert!(output.status.success(), "status {:?}", output.status);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Hello PDF"), "{text:?}");
}
