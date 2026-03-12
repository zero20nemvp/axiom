fn main() {
    if let Err(e) = axiom::cli::run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
