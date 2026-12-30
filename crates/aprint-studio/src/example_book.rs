//! Books opened from `studio/?book=`.

/// A book address from the page query: a display name and a fetch URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookQuery {
    pub name: String,
    pub url: String,
}

/// Resolve `book=` as an example file name, a URL relative to the player,
/// or an absolute `http`/`https` URL.
pub fn resolve_book_query(raw: &str) -> Option<BookQuery> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 2048 || raw.bytes().any(|byte| byte.is_ascii_control()) {
        return None;
    }
    if let Some(name) = example_book_name(raw) {
        return Some(BookQuery {
            name: name.to_string(),
            url: example_book_url(name),
        });
    }
    let name = book_file_name(raw)?;
    if is_http_url(raw) || is_player_relative(raw) {
        return Some(BookQuery {
            name,
            url: raw.to_string(),
        });
    }
    None
}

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

fn is_http_url(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let rest = if let Some(rest) = lower.strip_prefix("https://") {
        rest
    } else if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
}

fn is_player_relative(raw: &str) -> bool {
    if raw.contains('\\') || raw.contains("://") {
        return false;
    }
    if let Some((scheme, _)) = raw.split_once(':') {
        if !scheme.is_empty()
            && scheme.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'.' || byte == b'-'
            })
        {
            return false;
        }
    }
    true
}

fn book_file_name(raw: &str) -> Option<String> {
    let without_hash = raw.split('#').next().unwrap_or(raw);
    let without_query = without_hash.split('?').next().unwrap_or(without_hash);
    let name = without_query.rsplit('/').next().unwrap_or(without_query);
    if name.len() > 5 && name.to_ascii_lowercase().ends_with(".book") {
        Some(name.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{example_book_name, example_book_url, resolve_book_query};

    #[test]
    fn accepts_a_plain_example_file_name() {
        let open = resolve_book_query("invention-bach.book").expect("example");
        assert_eq!(open.name, "invention-bach.book");
        assert_eq!(open.url, "../exemples/books/invention-bach.book");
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
    fn accepts_a_url_relative_to_the_player() {
        let open = resolve_book_query("../exemples/books/menuet-bach.book").expect("relative");
        assert_eq!(open.name, "menuet-bach.book");
        assert_eq!(open.url, "../exemples/books/menuet-bach.book");
        let rooted = resolve_book_query("/exemples/books/menuet-bach.book").expect("rooted");
        assert_eq!(rooted.url, "/exemples/books/menuet-bach.book");
    }

    #[test]
    fn accepts_an_absolute_http_book_url() {
        let open = resolve_book_query("https://example.org/books/ode-joie-beethoven.book")
            .expect("absolute");
        assert_eq!(open.name, "ode-joie-beethoven.book");
        assert_eq!(
            open.url,
            "https://example.org/books/ode-joie-beethoven.book"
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
        assert_eq!(resolve_book_query("javascript:alert(1)"), None);
        assert_eq!(resolve_book_query("https://example.org/book.xml"), None);
        assert_eq!(resolve_book_query("file:///tmp/a.book"), None);
        assert_eq!(resolve_book_query(""), None);
    }
}
