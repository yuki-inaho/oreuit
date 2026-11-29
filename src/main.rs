fn main() {
    if let Err(error) = oreuit::run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}
