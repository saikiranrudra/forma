fn main() {
    if let Err(err) = forma::cli::execute() {
        forma::cli::render::eprint_error(&err);
        std::process::exit(err.exit_code());
    }
}
