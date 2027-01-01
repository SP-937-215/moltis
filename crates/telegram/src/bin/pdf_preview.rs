//! Child process for Telegram PDF previews.
//!
//! A panic here aborts only this process. The gateway treats a non-zero exit as
//! "no preview" and still acknowledges the Telegram update.

fn main() {
    let mut args = std::env::args();
    let _argv0 = args.next();
    let Some(path) = args.next() else {
        std::process::exit(2);
    };
    match pdf_extract::extract_text(&path) {
        Ok(text) => print!("{}", cap(&text)),
        Err(_) => std::process::exit(1),
    }
}

fn cap(text: &str) -> &str {
    const MAX_BYTES: usize = 16_000;
    if text.len() <= MAX_BYTES {
        return text;
    }
    let mut end = MAX_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
