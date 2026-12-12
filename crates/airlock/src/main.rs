fn main() {
    let code = airlock_cli::main_entry(std::env::args_os().collect());
    std::process::exit(code);
}
