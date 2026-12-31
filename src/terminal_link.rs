use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};
use url::Url;

#[derive(Debug, PartialEq)]
enum Target {
    Web(Url),
    Local(PathBuf),
}

fn resolve(project: &Path, text: &str) -> Result<Target> {
    ensure!(
        !text.is_empty() && !text.chars().any(char::is_control),
        "Invalid link"
    );
    let path = if text
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("file://"))
    {
        let url = Url::parse(text)?;
        ensure!(url.host_str().is_none(), "Remote file URL");
        url.to_file_path()
            .map_err(|_| anyhow::anyhow!("Invalid file URL"))?
    } else if text.contains("://") {
        let url = Url::parse(text)?;
        ensure!(
            matches!(url.scheme(), "https" | "http") && url.has_host(),
            "Unsupported URL"
        );
        return Ok(Target::Web(url));
    } else {
        // Strip compiler-style :line[:column] references, not a drive letter.
        let mut path = text;
        for _ in 0..2 {
            if let Some((prefix, n)) = path.rsplit_once(':')
                && !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
            {
                path = prefix;
            }
        }
        PathBuf::from(path)
    };
    let raw = path.to_string_lossy();
    let local = raw
        .strip_prefix(|c: char| c.is_ascii_alphabetic())
        .and_then(|s| s.strip_prefix(":"))
        .filter(|s| s.starts_with(['/', '\\']))
        .unwrap_or(&raw);
    ensure!(
        !local.is_empty() && !local.contains([':', '\0']),
        "Invalid path"
    );
    ensure!(
        !local.starts_with(['/', '\\']) || !local[1..].starts_with(['/', '\\']),
        "Network path"
    );
    let path = project.join(path).canonicalize()?;
    #[cfg(windows)]
    ensure!(
        matches!(path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::VerbatimDisk(_) | std::path::Prefix::Disk(_))),
        "Not a local drive"
    );
    let metadata = path.metadata()?;
    ensure!(
        metadata.is_file() || metadata.is_dir(),
        "Not a file or directory"
    );
    // Never pass scripts, shortcuts or executables to the default handler.
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut path = path;
    if ext == "app"
        || (metadata.is_file()
            && !matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "pdf" | "txt" | "md" | "log"
            ))
    {
        path.pop();
    }
    Ok(Target::Local(path))
}

pub(super) fn open(project: &Path, text: &str) -> Result<()> {
    let target = resolve(project, text)?;
    let value = match &target {
        Target::Web(url) => std::ffi::OsStr::new(url.as_str()),
        Target::Local(path) => path.as_os_str(),
    };
    #[cfg(windows)]
    {
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        use windows::core::{HSTRING, w};
        let value = value.to_string_lossy();
        let value = value.strip_prefix(r"\\?\").unwrap_or(&value);
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(value),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        ensure!(result.0 as isize > 32, "Shell open failed");
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        ensure!(
            std::process::Command::new(opener)
                .arg(value)
                .status()?
                .success(),
            "Open failed"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_links_keep_fragments_and_resolve_project_paths() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        let web = "https://example.org/#/p/credit-bank";
        assert_eq!(
            resolve(project, web).unwrap(),
            Target::Web(Url::parse(web).unwrap())
        );
        let image = project.join("生产 环境.png");
        std::fs::write(&image, []).unwrap();
        for text in [
            "./生产 环境.png:12:4",
            image.to_str().unwrap(),
            Url::from_file_path(&image).unwrap().as_str(),
        ] {
            assert_eq!(
                resolve(project, text).unwrap(),
                Target::Local(image.canonicalize().unwrap())
            );
        }
        std::fs::write(project.join("run.cmd"), []).unwrap();
        assert_eq!(
            resolve(project, "run.cmd").unwrap(),
            Target::Local(project.canonicalize().unwrap())
        );
        for link in [
            "javascript:alert(1)",
            "data:text/html,hi",
            "vscode://file/test",
            "file://host/share/test",
            r"\\host\share",
            "missing.png",
            "https://example.org/\n",
        ] {
            assert!(resolve(project, link).is_err(), "{link}");
        }
    }
}
