//! `adlo-server` entry point.

use adlo_server::{parse_config, run};

#[tokio::main]
async fn main() {
    let config = match parse_config(std::env::args().skip(1), |key| std::env::var(key).ok()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("adlo-server: {error}");
            std::process::exit(2);
        }
    };
    if let Err(error) = run(config).await {
        eprintln!("adlo-server: {error}");
        std::process::exit(1);
    }
}
