//! A Lilypad server on this computer, to try hosting online without asking a real one
//! (docs/HOST_ONLINE.md, "Tests"):
//!
//! ```text
//! cargo run -p coop-client --example lily_server -- FOLDER [PORT]
//! ```
//!
//! It writes its address to `FOLDER/address`, for `LILYPAD_SERVER`, and runs until it is stopped.
//! Its key stays in the folder, so that started again with the same port it has the same address.

use lilypad_server::{Config, Server};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("a folder"));
    let port: u16 = args.next().map_or(0, |p| p.parse().expect("a port"));
    std::fs::create_dir_all(&dir).expect("the folder");
    let key = lilypad::identity(&dir.join("key")).expect("a key");
    let rt = tokio::runtime::Runtime::new().expect("a runtime");
    rt.block_on(async {
        let start = || Server::start(Config::new(([127, 0, 0, 1], port).into(), key.clone()));
        let mut server = start().await;
        // (The port has to be free for TCP and UDP; the system may take a moment to give one back.)
        for _ in 0..50 {
            if server.is_ok() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            server = start().await;
        }
        let server = server.expect("a free port");
        let address = server.address("127.0.0.1").to_string();
        std::fs::write(dir.join("address"), &address).expect("the address file");
        println!("{address}");
        std::future::pending::<()>().await;
    });
}
