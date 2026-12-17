fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(paw_cursor_cli::run(&args));
}
