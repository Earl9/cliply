use std::path::{Component, Path, PathBuf};

/// Validate once and preserve the literal path for files, registry values and shortcuts.
/// Do not trim, unquote, expand environment variables or resolve relative paths.
pub(crate) fn validate_install_dir(value: &str) -> Result<PathBuf, &'static str> {
    if value.trim().is_empty() {
        return Err("请选择安装目录");
    }
    let path = Path::new(value);
    if !path.is_absolute()
        || value.contains(['\0', '"'])
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err("安装目录必须是绝对路径，且不能包含上级目录跳转");
    }
    #[cfg(windows)]
    validate_windows_path(path, value)?;
    Ok(path.to_path_buf())
}

#[cfg(windows)]
fn validate_windows_path(path: &Path, value: &str) -> Result<(), &'static str> {
    use std::path::Prefix;

    let invalid = "安装目录必须是非根目录的普通绝对路径，且不能包含设备名、路径别名或非法字符";
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(invalid);
    };
    match prefix.kind() {
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            for part in [server, share] {
                if !part.to_str().is_some_and(valid_windows_component) {
                    return Err(invalid);
                }
            }
        }
        _ => return Err(invalid),
    }
    // Components normalizes away `.` on ordinary paths. Inspect the original text
    // as well, so Windows/.NET/Shell never disagree about the path's meaning.
    let tail = &value[prefix.as_os_str().len()..];
    if tail
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .any(|part| !valid_windows_component(part))
        || !components.any(|part| matches!(part, Component::Normal(_)))
    {
        return Err(invalid);
    }
    Ok(())
}

#[cfg(windows)]
fn valid_windows_component(part: &str) -> bool {
    if part.ends_with(['.', ' ']) || part.chars().any(|ch| ch < ' ' || "<>:\"|?*".contains(ch)) {
        return false;
    }
    // Win32 treats these names as devices even with an extension (CON.txt), and
    // accepts the superscript digit variants of COM/LPT. Never silently rewrite.
    let stem = part.split('.').next().unwrap_or(part).trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }
    !["COM", "LPT"].iter().any(|prefix| {
        upper.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_relative_and_parent_paths() {
        for value in [
            "",
            " ",
            "Cliply",
            "C:Cliply",
            "C:",
            "..",
            "../Cliply",
            "C:\\a\\..\\Cliply",
            "C:/a/../Cliply",
        ] {
            assert!(validate_install_dir(value).is_err(), "{value:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn preserves_literal_absolute_windows_paths() {
        for value in [
            r"C:\Program Files\Cliply",
            r"C:\中文 %USERNAME% & ! (安装) ' [目录] $x ` ; = ,\Cliply",
            r"C:/中文 空格/Cliply",
            r"\\server\share\Cliply",
            r"\\?\C:\中文 空格\Cliply",
            r"\\?\UNC\server\share\中文 空格\Cliply",
        ] {
            assert_eq!(validate_install_dir(value).unwrap(), PathBuf::from(value));
        }
    }

    #[cfg(windows)]
    #[test]
    fn rejects_roots_devices_streams_and_win32_aliases() {
        for value in [
            r"\Cliply",
            r"C:\",
            r"\\server\share",
            r"\\?\C:\",
            r"\\?\UNC\server\share\",
            r"\\.\PhysicalDrive0",
            r"\\.\C:\Cliply",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\Cliply",
            r"\\?\C:\a\..\Cliply",
            r"C:\a\.. \Cliply",
            r"C:\a\.\Cliply",
            r"C:\a.\Cliply",
            r"C:\Cliply ",
            r"C:\Cliply:stream",
            r"C:\NUL\Cliply",
            r"C:\con.txt",
            r"C:\COM1.log",
            r"C:\lpt²",
            r"C:\CONIN$",
            r"C:\Clip*ly",
            r"C:\Clip?ly",
            r"C:\Clip|ly",
            r"C:\Clip<ly",
            "C:\\Cliply\0bad",
            "C:\\Cliply\nbad",
            "\"C:\\Cliply\"",
        ] {
            assert!(validate_install_dir(value).is_err(), "{value:?}");
        }
    }
}
