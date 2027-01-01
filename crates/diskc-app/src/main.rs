//! DiskClean (Rust): the desktop window and the command line modes share one binary.
//! Started without arguments (or with --demo / --shots) it opens the window; the text modes are
//! listed by --help.

#![windows_subsystem = "windows"]

mod cli;
mod gui;

fn main() {
    diskc_core::crash::install_panic_hook();
    let args: Vec<String> = std::env::args().skip(1).collect();

    if cli::is_command(&args) {
        // A windowed program has no console of its own; borrow the terminal that started us so
        // --help, --scan-report and friends can print there.
        attach_console();
        let code = match std::panic::catch_unwind(|| cli::run(&args)) {
            Ok(code) => code,
            Err(_) => {
                cli::error("出错：程序内部发生错误，详细信息已写入崩溃日志（%LOCALAPPDATA%\\DiskClean\\crash.log）。");
                1
            }
        };
        std::process::exit(code);
    }

    if let Some(bad) = cli::unknown_arg(&args) {
        attach_console();
        cli::error(&format!("不认识的参数：{bad}"));
        cli::error("");
        cli::usage();
        std::process::exit(2);
    }

    std::process::exit(gui::run(args));
}

#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, SetConsoleCP, SetConsoleOutputCP};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
        // UTF-8 so Chinese text is readable in the terminal.
        SetConsoleOutputCP(65001);
        SetConsoleCP(65001);
    }
}

#[cfg(not(windows))]
fn attach_console() {}
