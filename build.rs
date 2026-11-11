use clap_complete::{Shell, generate_to};
use std::env;
use std::fs;

include!("src/bin/todor/clap_app.rs");

fn main() {
    println!("cargo:rerun-if-changed=src/bin/todor/clap_app.rs");

    let outdir = match env::var_os("OUT_DIR") {
        Some(outdir) => outdir,
        None => {
            println!("Environment variable OUT_DIR not found.");
            std::process::exit(1);
        }
    };

    fs::create_dir_all(&outdir).unwrap();

    let mut app = build_cli();
    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell] {
        generate_to(shell, &mut app, "todor", &outdir).unwrap();
    }
}
