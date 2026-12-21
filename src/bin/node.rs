//! Headless RAM Connect worker. Run this on every non-GUI PC.
fn main() {
    if let Err(error) = ram_connect_poc::node_service::start_service() {
        eprintln!("Could not start RAM Connect worker: {error}");
        std::process::exit(1);
    }
    println!("RAM Connect headless worker is running. TCP API and UDP discovery use port 8765.");
    println!("Keep this process running; stop it with Ctrl+C.");
    loop {
        std::thread::park();
    }
}
