//! Runtime base-path detection so routes and assets work identically under `/` and `/Playground/`.

pub fn detected_base() -> &'static str {
    let path = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .unwrap_or_default();
    if path == "/Playground" || path.starts_with("/Playground/") {
        "/Playground"
    } else if path == "/playground" || path.starts_with("/playground/") {
        "/playground"
    } else {
        ""
    }
}

pub fn route_href(subpath: &str) -> String {
    let clean = if subpath.starts_with('/') {
        subpath.to_string()
    } else {
        format!("/{subpath}")
    };
    let base = detected_base();
    if base.is_empty() {
        clean
    } else if clean == "/" {
        format!("{base}/")
    } else {
        format!("{base}{clean}")
    }
}

pub fn asset_url(relative: &str) -> String {
    let trimmed = relative.trim_start_matches('/');
    let base = detected_base();
    if base.is_empty() {
        format!("/{trimmed}")
    } else {
        format!("{base}/{trimmed}")
    }
}

pub fn strip_base(pathname: &str) -> String {
    let base = detected_base();
    if !base.is_empty() && pathname.starts_with(base) {
        let rest = &pathname[base.len()..];
        if rest.is_empty() {
            "/".to_string()
        } else {
            rest.to_string()
        }
    } else if pathname.is_empty() {
        "/".to_string()
    } else {
        pathname.to_string()
    }
}
