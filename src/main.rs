//! Executable wrapper over [`rust_prefix_cache_estimator::cli::run`].

use std::io;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = rust_prefix_cache_estimator::cli::run(
        &args,
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    std::process::exit(code);
}
