pub mod clipboard;
pub mod diagnostics;
pub mod settings;
pub mod sync;
pub mod update;

use crate::logger;
use crate::runtime::AppContext;

pub(super) fn command_error(
    app: &AppContext,
    command: &str,
    error: impl std::fmt::Display,
) -> String {
    let raw = error.to_string();
    logger::error(app, command, &raw);
    user_friendly_error(command, &raw)
}

fn user_friendly_error(command: &str, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();

    if lower.contains("密码错误")
        || lower.contains("decrypt")
        || lower.contains("wrong password")
        || lower.contains("aead")
    {
        return "同步密码错误或同步包已损坏。".to_string();
    }

    if lower.contains("同步包版本不兼容")
        || lower.contains("加密方式不兼容")
        || lower.contains("version")
    {
        return "同步包版本不兼容。".to_string();
    }

    if lower.contains("文件格式不正确")
        || lower.contains("file format")
        || lower.contains("manifest 格式")
        || lower.contains("expected value")
    {
        return "同步包格式不正确或文件已损坏。".to_string();
    }

    if lower.contains("rolled back") || lower.contains("已回滚") {
        return "导入失败，数据库已回滚，本机剪贴板历史记录未更改。".to_string();
    }

    if lower.contains("webdav")
        || lower.contains("ftp")
        || lower.contains("ftps")
        || lower.contains("远程")
        || lower.contains("目录")
        || lower.contains("connect")
        || lower.contains("login")
    {
        return "远程目录不可访问，请检查地址、账号权限和网络连接。".to_string();
    }

    if command.contains("paste") || lower.contains("paste") || lower.contains("foreground") {
        if raw.contains("原粘贴窗口") {
            return "未能恢复原粘贴窗口，已停止自动粘贴。内容已复制，请返回目标输入框，使用右键菜单粘贴，或重新唤起 Cliply 后重试。".to_string();
        }
        return "无法粘贴到目标窗口。已尝试将内容复制到剪贴板。".to_string();
    }

    if lower.contains("not found")
        || lower.contains("no rows")
        || lower.contains("记录不存在")
        || lower.contains("记录未找到")
    {
        return "记录不存在或已被删除，请刷新列表后重试。".to_string();
    }

    if command.contains("copy") || lower.contains("clipboard") || lower.contains("剪贴板") {
        return "剪贴板写入失败，请稍后重试。".to_string();
    }

    if lower.contains("image") || lower.contains("图片") || lower.contains("bmp") {
        return "图片读取失败，原图可能已被移动或删除。".to_string();
    }

    if lower.contains("database")
        || lower.contains("数据库")
        || lower.contains("sqlite")
        || lower.contains("readonly")
        || lower.contains("locked")
        || lower.contains("constraint")
    {
        return "数据库写入失败，请检查磁盘空间、文件权限或稍后重试。".to_string();
    }

    raw.to_string()
}
