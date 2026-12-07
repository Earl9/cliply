#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod install_path;
mod installer;
mod payload;
mod platform;
mod self_cleanup;
mod window;

fn main() {
    if let Err(error) = app::run() {
        eprintln!("无法启动 Cliply 安装程序：{error}");
        std::process::exit(1);
    }
}
