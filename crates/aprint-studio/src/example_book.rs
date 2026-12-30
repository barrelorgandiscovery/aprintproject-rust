//! Public example books opened from `studio/?book=`.

/// A `.book` file name with no path, as used by the example pages.
pub fn example_book_name(raw: &str) -> Option<&str> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 128 {
        return None;
    }
    let stem = name.strip_suffix(".book")?;
    if stem.is_empty() {
        return None;
    }
    if !stem
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return None;
    }
    Some(name)
}

/// Page-relative URL of a public example book, from the studio page.
pub fn example_book_url(name: &str) -> String {
    format!("../exemples/books/{name}")
}

#[cfg(test)]
mod tests {
    use super::{example_book_name, example_book_url};

    #[test]
    fn accepts_a_plain_example_file_name() {
        assert_eq!(
            example_book_name("invention-bach.book"),
            Some("invention-bach.book")
        );
        assert_eq!(
            example_book_url("invention-bach.book"),
            "../exemples/books/invention-bach.book"
        );
    }

    #[test]
    fn rejects_a_path_or_another_extension() {
        assert_eq!(
            example_book_name("../exemples/books/invention-bach.book"),
            None
        );
        assert_eq!(example_book_name("invention-bach.xml"), None);
        assert_eq!(example_book_name("invention bach.book"), None);
        assert_eq!(example_book_name(""), None);
    }
}
