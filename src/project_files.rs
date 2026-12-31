use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use serde::Serialize;
use std::cmp::Ordering;
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_DIR_ENTRIES: usize = 4_096;
const MAX_SYMBOL_BYTES: usize = 512;
const BINARY_SAMPLE_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct DirEntry {
    name: String,
    is_dir: bool,
}

pub(crate) fn request(root: &Path, query: &str) -> Result<serde_json::Value, &'static str> {
    let (mut op, mut path, mut line, mut symbol) = (None, None, None, None);
    for (key, value) in url::form_urlencoded::parse(query.trim_start_matches('?').as_bytes()) {
        let field = match key.as_ref() {
            "op" => &mut op,
            "path" => &mut path,
            "line" => &mut line,
            "symbol" => &mut symbol,
            _ => continue,
        };
        if field.replace(value).is_some() {
            return Err("invalid");
        }
    }

    let root = canonicalize_root(root)?;
    let path = path.as_deref().unwrap_or("");
    match op.as_deref() {
        Some("list") => {
            let entries = list_entries(&root, path, MAX_DIR_ENTRIES)?;
            Ok(serde_json::json!({ "entries": entries }))
        }
        Some("read") => Ok(serde_json::json!({ "text": read_text(&root, path)? })),
        Some("image") => Ok(serde_json::json!({ "src": read_image(&root, path)? })),
        Some("definition") => {
            let line = line
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|n| *n > 0)
                .ok_or("invalid")?;
            let sym = symbol.as_deref().ok_or("invalid")?;
            if sym.is_empty() || sym.len() > MAX_SYMBOL_BYTES || sym.chars().any(char::is_control) {
                return Err("invalid");
            }
            let file = resolve_regular_file(&root, path)?;
            let rel = file.strip_prefix(&root).map_err(|_| "denied")?;
            let name = rel.to_str().ok_or("invalid")?.replace('\\', "/");
            let definitions = crate::definitions::lookup(&root, &name, line, sym)?;
            Ok(serde_json::json!({ "definitions": definitions }))
        }
        _ => Err("invalid"),
    }
}

/// The HTTP handler canonicalizes the project once for the entire lookup.
pub(crate) fn read_text(canon_root: &Path, relative: &str) -> Result<String, &'static str> {
    if !is_local_canonical_path(canon_root) {
        return Err("denied");
    }
    let canon_file = resolve_regular_file(canon_root, relative)?;
    let bytes = read_bounded_file(&canon_file, MAX_TEXT_BYTES)?;
    if is_binary_data(&bytes) {
        return Err("binary");
    }
    String::from_utf8(bytes).map_err(|_| "utf8")
}

fn read_image(canon_root: &Path, relative: &str) -> Result<String, &'static str> {
    validate_relative_syntax(relative, false)?;
    let _ = image_mime_for_path(Path::new(relative))?;
    let canon_file = resolve_regular_file(canon_root, relative)?;
    let mime = image_mime_for_path(&canon_file)?;
    let bytes = read_bounded_file(&canon_file, MAX_IMAGE_BYTES)?;

    let encoded_len = bytes.len().div_ceil(3) * 4;
    let mut src = String::with_capacity(5 + mime.len() + 8 + encoded_len);
    src.push_str("data:");
    src.push_str(mime);
    src.push_str(";base64,");
    BASE64_STD.encode_string(&bytes, &mut src);
    Ok(src)
}

fn list_entries(
    canon_root: &Path,
    relative: &str,
    max_entries: usize,
) -> Result<Vec<DirEntry>, &'static str> {
    let dir_path = resolve_in_root(canon_root, relative, true)?;
    let meta = fs::metadata(&dir_path).map_err(map_io_err)?;
    if !meta.file_type().is_dir() {
        return Err("invalid");
    }

    let read_dir = fs::read_dir(&dir_path).map_err(map_io_err)?;
    let mut entries = Vec::new();
    for (index, item) in read_dir.enumerate() {
        if index >= max_entries * 4 {
            return Err("too_large");
        }
        let entry = item.map_err(map_io_err)?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.is_empty()
            || name.contains([':', '/', '\\'])
            || name.chars().any(char::is_control)
            || is_windows_reserved_name(&name)
        {
            continue;
        }

        let Ok(ft) = entry.file_type() else {
            continue;
        };

        let ft = if ft.is_symlink() {
            let Ok(target) = fs::canonicalize(entry.path()) else {
                continue;
            };
            if !target.starts_with(canon_root) {
                continue;
            }
            let Ok(meta) = target.metadata() else {
                continue;
            };
            meta.file_type()
        } else {
            ft
        };
        if !ft.is_file() && !ft.is_dir() {
            continue;
        }
        let is_dir = ft.is_dir();
        if entries.len() >= max_entries {
            return Err("too_large");
        }
        entries.push(DirEntry { name, is_dir });
    }

    entries.sort_unstable_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| cmp_entry_names(&a.name, &b.name))
    });
    Ok(entries)
}

fn cmp_entry_names(a: &str, b: &str) -> Ordering {
    a.chars()
        .flat_map(char::to_lowercase)
        .cmp(b.chars().flat_map(char::to_lowercase))
        .then_with(|| a.cmp(b))
}

fn canonicalize_root(root: &Path) -> Result<PathBuf, &'static str> {
    if !is_local_canonical_path(root) {
        return Err("denied");
    }
    let canon = fs::canonicalize(root).map_err(map_io_err)?;
    if !is_local_canonical_path(&canon) {
        return Err("denied");
    }
    let meta = fs::metadata(&canon).map_err(map_io_err)?;
    if !meta.file_type().is_dir() {
        return Err("invalid");
    }
    Ok(canon)
}

fn is_local_canonical_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::Prefix;
        matches!(
            path.components().next(),
            Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::VerbatimDisk(_) | Prefix::Disk(_))
        )
    }
    #[cfg(not(windows))]
    {
        let raw = path.as_os_str().to_string_lossy();
        !raw.starts_with("//") && matches!(path.components().next(), Some(Component::RootDir))
    }
}

fn validate_relative_syntax(relative: &str, allow_empty: bool) -> Result<(), &'static str> {
    if relative.chars().any(char::is_control) {
        return Err("invalid");
    }
    if !allow_empty && (relative.is_empty() || relative.ends_with(['/', '\\'])) {
        return Err("invalid");
    }
    if relative.contains("://") {
        return Err("invalid");
    }
    if let Some(colon_idx) = relative.find(':') {
        let prefix = &relative[..colon_idx];
        if matches_url_scheme(prefix) {
            return Err("invalid");
        }
        return Err("denied");
    }
    if relative.starts_with(['/', '\\']) {
        return Err("denied");
    }
    Ok(())
}

fn matches_url_scheme(prefix: &str) -> bool {
    prefix.eq_ignore_ascii_case("data")
        || prefix.eq_ignore_ascii_case("javascript")
        || prefix.eq_ignore_ascii_case("vbscript")
        || prefix.eq_ignore_ascii_case("mailto")
        || prefix.eq_ignore_ascii_case("about")
        || prefix.eq_ignore_ascii_case("blob")
        || prefix.eq_ignore_ascii_case("file")
        || prefix.eq_ignore_ascii_case("http")
        || prefix.eq_ignore_ascii_case("https")
}

fn resolve_regular_file(canon_root: &Path, relative: &str) -> Result<PathBuf, &'static str> {
    let canon_target = resolve_in_root(canon_root, relative, false)?;
    let meta = fs::metadata(&canon_target).map_err(map_io_err)?;
    if !is_regular_file(&meta) {
        return Err("invalid");
    }
    Ok(canon_target)
}

fn resolve_in_root(
    canon_root: &Path,
    relative: &str,
    allow_empty: bool,
) -> Result<PathBuf, &'static str> {
    validate_relative_syntax(relative, allow_empty)?;

    let mut candidate = canon_root.to_path_buf();
    for part in relative.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." if candidate == canon_root => return Err("denied"),
            ".." => {
                candidate.pop();
            }
            _ if is_windows_reserved_name(part) => return Err("denied"),
            _ => candidate.push(part),
        }
    }
    let target = candidate.canonicalize().map_err(map_io_err)?;
    if !target.starts_with(canon_root) {
        return Err("denied");
    }
    Ok(target)
}

fn read_bounded_file(canon_file: &Path, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
    let file = File::open(canon_file).map_err(map_io_err)?;
    let meta = file.metadata().map_err(map_io_err)?;
    if !is_regular_file(&meta) {
        return Err("invalid");
    }
    let len = meta.len();
    if len > max_bytes as u64 {
        return Err("too_large");
    }

    let cap = (len as usize).min(max_bytes + 1);
    let mut buf = Vec::with_capacity(cap);
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(map_io_err)?;
    if buf.len() > max_bytes {
        return Err("too_large");
    }
    Ok(buf)
}

fn is_regular_file(meta: &Metadata) -> bool {
    if !meta.file_type().is_file() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_DEVICE: u32 = 0x40;
        if (meta.file_attributes() & FILE_ATTRIBUTE_DEVICE) != 0 {
            return false;
        }
    }
    true
}

fn is_binary_data(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    if bytes.contains(&0) {
        return true;
    }
    let sample = &bytes[..bytes.len().min(BINARY_SAMPLE_BYTES)];
    let suspicious = sample
        .iter()
        .filter(|&&b| matches!(b, 0x01..=0x08 | 0x0E..=0x1A | 0x1C..=0x1F))
        .count();
    suspicious * 10 > sample.len()
}

fn image_mime_for_path(path: &Path) -> Result<&'static str, &'static str> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or("unsupported")?;
    if ext.eq_ignore_ascii_case("png") {
        Ok("image/png")
    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        Ok("image/jpeg")
    } else if ext.eq_ignore_ascii_case("gif") {
        Ok("image/gif")
    } else if ext.eq_ignore_ascii_case("webp") {
        Ok("image/webp")
    } else {
        Err("unsupported")
    }
}

fn is_windows_reserved_name(seg: &str) -> bool {
    let trimmed = seg.trim_end_matches([' ', '.']);
    let stem = trimmed.split('.').next().unwrap_or("");
    match stem.len() {
        3 => {
            stem.eq_ignore_ascii_case("CON")
                || stem.eq_ignore_ascii_case("PRN")
                || stem.eq_ignore_ascii_case("AUX")
                || stem.eq_ignore_ascii_case("NUL")
        }
        4 => {
            let bytes = stem.as_bytes();
            (bytes[..3].eq_ignore_ascii_case(b"COM") || bytes[..3].eq_ignore_ascii_case(b"LPT"))
                && bytes[3].is_ascii_digit()
                && bytes[3] != b'0'
        }
        _ => false,
    }
}

fn map_io_err(err: io::Error) -> &'static str {
    match err.kind() {
        io::ErrorKind::NotFound => "missing",
        io::ErrorKind::PermissionDenied => "denied",
        _ => "invalid",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_sorts_directories_first_and_ignores_project_param() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("src")).unwrap();
        fs::create_dir(root.join("Assets")).unwrap();
        fs::write(root.join("README.md"), "# Mux\n").unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\n").unwrap();
        fs::write(root.join("main.rs"), "fn main() {}\n").unwrap();
        fs::write(root.join("src").join("lib.rs"), "pub fn run() {}\n").unwrap();

        let root_val = request(root, "op=list&path=&project=ignored-name").unwrap();
        assert_eq!(
            root_val,
            serde_json::json!({
                "entries": [
                    { "name": "Assets", "is_dir": true },
                    { "name": "src", "is_dir": true },
                    { "name": "Cargo.toml", "is_dir": false },
                    { "name": "main.rs", "is_dir": false },
                    { "name": "README.md", "is_dir": false },
                ]
            })
        );

        let omitted_path = request(root, "?op=list").unwrap();
        assert_eq!(omitted_path, root_val);

        let sub_val = request(root, "op=list&path=src").unwrap();
        assert_eq!(
            sub_val,
            serde_json::json!({
                "entries": [
                    { "name": "lib.rs", "is_dir": false },
                ]
            })
        );

        assert_eq!(request(root, "op=list&path=main.rs"), Err("invalid"));
        assert_eq!(request(root, "op=list&path=missing_dir"), Err("missing"));
    }

    #[test]
    fn directory_listing_enforces_entry_bound() {
        let tmp = tempfile::tempdir().unwrap();
        let canon = canonicalize_root(tmp.path()).unwrap();
        for i in 0..4 {
            fs::write(canon.join(format!("f{i}.txt")), "ok").unwrap();
        }
        assert_eq!(list_entries(&canon, "", 4).unwrap().len(), 4);
        assert_eq!(list_entries(&canon, "", 3), Err("too_large"));
    }

    #[test]
    fn read_text_validates_utf8_binary_and_2mib_limit() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let canon = root.canonicalize().unwrap();

        fs::write(
            root.join("hello.rs"),
            "fn 问候() -> &'static str { \"你好\" }\n",
        )
        .unwrap();
        fs::write(root.join("empty.txt"), b"").unwrap();
        fs::write(root.join("笔1.md"), "笔记").unwrap();
        assert_eq!(read_text(&canon, "笔1.md").unwrap(), "笔记");
        fs::write(root.join("has-nul.bin"), b"abc\0def").unwrap();
        fs::write(root.join("ctrl.bin"), [0x03u8; 64]).unwrap();
        fs::write(root.join("latin1.txt"), [b'c', b'a', b'f', 0xE9]).unwrap();
        fs::write(root.join("exact.txt"), vec![b'a'; MAX_TEXT_BYTES]).unwrap();
        fs::write(root.join("over.txt"), vec![b'a'; MAX_TEXT_BYTES + 1]).unwrap();
        fs::create_dir(root.join("sub")).unwrap();

        assert_eq!(
            read_text(&canon, "hello.rs").unwrap(),
            "fn 问候() -> &'static str { \"你好\" }\n"
        );
        assert_eq!(read_text(&canon, "empty.txt").unwrap(), "");
        assert_eq!(
            request(root, "op=read&path=hello.rs").unwrap(),
            serde_json::json!({ "text": "fn 问候() -> &'static str { \"你好\" }\n" })
        );

        assert_eq!(
            read_text(&canon, "exact.txt").unwrap().len(),
            MAX_TEXT_BYTES
        );
        assert_eq!(read_text(&canon, "over.txt"), Err("too_large"));
        assert_eq!(read_text(&canon, "has-nul.bin"), Err("binary"));
        assert_eq!(read_text(&canon, "ctrl.bin"), Err("binary"));
        assert_eq!(read_text(&canon, "latin1.txt"), Err("utf8"));
        assert_eq!(read_text(&canon, "nope.txt"), Err("missing"));
        assert_eq!(read_text(&canon, "sub"), Err("invalid"));
        assert_eq!(read_text(&canon, "hello.rs/"), Err("invalid"));
        assert_eq!(read_text(&canon, ""), Err("invalid"));
        assert_eq!(read_text(&canon, "."), Err("invalid"));
    }

    #[test]
    fn guards_traversal_unc_ads_urls_and_reserved_names() {
        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("project");
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(outer.path().join("outside.txt"), "secret").unwrap();
        fs::write(root.join("inside.txt"), "visible").unwrap();
        let canon = root.canonicalize().unwrap();

        // In-root normalized traversal (e.g. Markdown relative paths) stays inside root.
        assert_eq!(read_text(&canon, "docs/../inside.txt").unwrap(), "visible");

        for denied in [
            "..",
            "../outside.txt",
            r"..\outside.txt",
            "docs/../../outside.txt",
            "/etc/passwd",
            r"\Windows\win.ini",
            r"\\server\share\secret.txt",
            "//server/share/secret.txt",
            r"\\?\C:\Windows\win.ini",
            r"\\.\NUL",
            r"C:\Windows\win.ini",
            "C:outside.txt",
            "inside.txt:hidden",
            "inside.txt::$DATA",
            ":stream",
            "CON",
            "nul.txt",
            "docs/com1.log",
            "LPT9",
        ] {
            assert_eq!(read_text(&canon, denied), Err("denied"), "path: {denied}");
        }

        for invalid in [
            "https://example.com/inside.txt",
            "http://127.0.0.1/inside.txt",
            "file:///C:/inside.txt",
            "data:text/plain;base64,SGVsbG8=",
            "javascript:alert(1)",
            "inside\0.txt",
            "inside\n.txt",
        ] {
            assert_eq!(
                read_text(&canon, invalid),
                Err("invalid"),
                "path: {invalid}"
            );
        }

        // UNC roots are rejected before any filesystem/network access.
        assert_eq!(
            request(Path::new(r"\\127.0.0.1\share\project"), "op=list"),
            Err("denied")
        );
        assert_eq!(
            read_text(Path::new("//server/share/project"), "inside.txt"),
            Err("denied")
        );
    }

    #[test]
    fn guards_symlink_escapes_and_filters_listing() {
        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("project");
        let outside_dir = outer.path().join("outside_dir");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside_dir).unwrap();

        let outside_file = outside_dir.join("secret.txt");
        fs::write(&outside_file, "top-secret").unwrap();
        fs::write(root.join("ok.txt"), "safe").unwrap();

        let escape_file_link = root.join("escape_file.txt");
        let escape_dir_link = root.join("escape_dir");
        let inside_link = root.join("alias_ok.txt");

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside_file, &escape_file_link).unwrap();
            std::os::unix::fs::symlink(&outside_dir, &escape_dir_link).unwrap();
            std::os::unix::fs::symlink(root.join("ok.txt"), &inside_link).unwrap();
        }
        #[cfg(windows)]
        {
            if let Err(err) = std::os::windows::fs::symlink_file(&outside_file, &escape_file_link) {
                if err.raw_os_error() == Some(1314) {
                    return;
                }
                panic!("symlink_file failed: {err}");
            }
            std::os::windows::fs::symlink_dir(&outside_dir, &escape_dir_link).unwrap();
            std::os::windows::fs::symlink_file(root.join("ok.txt"), &inside_link).unwrap();
        }

        let canon = root.canonicalize().unwrap();
        assert_eq!(read_text(&canon, "escape_file.txt"), Err("denied"));
        assert_eq!(read_text(&canon, "escape_dir/secret.txt"), Err("denied"));
        assert_eq!(request(&root, "op=list&path=escape_dir"), Err("denied"));
        assert_eq!(read_text(&canon, "alias_ok.txt").unwrap(), "safe");

        // Escaping symlinks must not appear in directory listings.
        let listed = request(&root, "op=list").unwrap();
        assert_eq!(
            listed,
            serde_json::json!({
                "entries": [
                    { "name": "alias_ok.txt", "is_dir": false },
                    { "name": "ok.txt", "is_dir": false },
                ]
            })
        );
    }

    #[test]
    fn image_op_encodes_allowed_formats_and_rejects_unsupported_or_remote() {
        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("project");
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join("assets")).unwrap();
        fs::write(outer.path().join("outside.png"), b"out").unwrap();

        let png_bytes = b"\x89PNG\r\n\x1a\npayload";
        fs::write(root.join("assets").join("shot.PNG"), png_bytes).unwrap();
        fs::write(root.join("assets").join("photo.jpeg"), b"jpgbytes").unwrap();
        fs::write(root.join("assets").join("anim.gif"), b"GIF89a").unwrap();
        fs::write(root.join("assets").join("hero.webp"), b"RIFFwebp").unwrap();
        fs::write(
            root.join("assets").join("vector.svg"),
            b"<svg onload=alert(1)>",
        )
        .unwrap();
        fs::write(root.join("assets").join("legacy.bmp"), b"BM").unwrap();
        fs::write(root.join("assets").join("noext"), b"raw").unwrap();

        let res = request(&root, "op=image&path=docs%2F..%2Fassets%2Fshot.PNG").unwrap();
        let expected_b64 = BASE64_STD.encode(png_bytes);
        assert_eq!(
            res,
            serde_json::json!({ "src": format!("data:image/png;base64,{expected_b64}") })
        );

        let jpg_res = request(&root, "op=image&path=assets/photo.jpeg").unwrap();
        assert!(
            jpg_res["src"]
                .as_str()
                .unwrap()
                .starts_with("data:image/jpeg;base64,")
        );
        assert!(
            request(&root, "op=image&path=assets/anim.gif").unwrap()["src"]
                .as_str()
                .unwrap()
                .starts_with("data:image/gif;base64,")
        );
        assert!(
            request(&root, "op=image&path=assets/hero.webp").unwrap()["src"]
                .as_str()
                .unwrap()
                .starts_with("data:image/webp;base64,")
        );

        // Unsupported extensions (explicitly including SVG) are blocked.
        for bad_ext in [
            "op=image&path=assets/vector.svg",
            "op=image&path=assets/missing.SVG",
            "op=image&path=assets/legacy.bmp",
            "op=image&path=assets/icon.ico",
            "op=image&path=assets/noext",
            "op=image&path=docs/readme.md",
        ] {
            assert_eq!(request(&root, bad_ext), Err("unsupported"), "{bad_ext}");
        }

        // External URLs and traversal are blocked.
        assert_eq!(
            request(&root, "op=image&path=https%3A%2F%2Fexample.com%2Fshot.png"),
            Err("invalid")
        );
        assert_eq!(
            request(&root, "op=image&path=data%3Aimage%2Fpng%3Bbase64%2CAAAA"),
            Err("invalid")
        );
        assert_eq!(
            request(&root, "op=image&path=..%2Foutside.png"),
            Err("denied")
        );

        // 5 MiB limit (larger than 2 MiB text cap is allowed up to 5 MiB).
        fs::write(
            root.join("assets").join("3mb.png"),
            vec![7u8; 3 * 1024 * 1024],
        )
        .unwrap();
        assert!(request(&root, "op=image&path=assets/3mb.png").is_ok());

        fs::write(
            root.join("assets").join("over5mb.png"),
            vec![7u8; MAX_IMAGE_BYTES + 1],
        )
        .unwrap();
        assert_eq!(
            request(&root, "op=image&path=assets/over5mb.png"),
            Err("too_large")
        );
    }

    #[test]
    fn request_validates_query_parameters_and_definition_inputs() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("a.rs"), "fn demo() {}\n").unwrap();

        assert_eq!(request(root, ""), Err("invalid"));
        assert_eq!(request(root, "op=unknown"), Err("invalid"));
        assert_eq!(request(root, "op=list&op=read&path=a.rs"), Err("invalid"));
        assert_eq!(request(root, "op=read"), Err("invalid"));
        assert_eq!(request(root, "op=image"), Err("invalid"));
        assert_eq!(
            request(root, "op=definition&path=a.rs&line=0&symbol=demo"),
            Err("invalid")
        );
        assert_eq!(
            request(root, "op=definition&path=a.rs&line=abc&symbol=demo"),
            Err("invalid")
        );
        assert_eq!(
            request(root, "op=definition&path=a.rs&line=1&symbol="),
            Err("invalid")
        );
        assert_eq!(
            request(root, "op=definition&path=..%2Fa.rs&line=1&symbol=demo"),
            Err("denied")
        );
    }
}
