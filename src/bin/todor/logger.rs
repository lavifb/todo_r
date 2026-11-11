use env_logger::fmt::Formatter;
use env_logger::fmt::style::{AnsiColor, Style};
use log::Record;
use std::io::Write;

pub fn init_logger(verbose: bool) {
    let log_env = if verbose {
        env_logger::Env::default().default_filter_or("info")
    } else {
        env_logger::Env::default().default_filter_or("error")
    };

    env_logger::Builder::from_env(log_env)
        .format(todor_fmt)
        .target(env_logger::Target::Stderr)
        .init();
}

fn todor_fmt(buf: &mut Formatter, record: &Record) -> std::io::Result<()> {
    let color = match record.level() {
        log::Level::Error => AnsiColor::Red,
        log::Level::Warn => AnsiColor::Yellow,
        _ => AnsiColor::White,
    };
    let style = Style::new().fg_color(Some(color.into()));

    let log_prefix = match record.module_path() {
        Some(mod_path) => format!("[{} {}]", mod_path, record.level()),
        None => format!("[{}]", record.level()),
    };

    writeln!(buf, "{style}{log_prefix}{style:#}: {}", record.args())
}
