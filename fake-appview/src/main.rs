//! Runs the fake appview: `fake-appview [--port 8787]`, on 127.0.0.1.

use fake_appview::{Seed, router};

#[tokio::main]
async fn main() {
    let mut port: u16 = 8787;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--port", Some(value)) => port = value.parse().expect("--port takes a number"),
            _ => {
                eprintln!("usage: fake-appview [--port 8787]");
                std::process::exit(2);
            }
        }
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .unwrap_or_else(|e| panic!("can't listen on 127.0.0.1:{port}: {e}"));
    eprintln!("fake appview on http://127.0.0.1:{port}");
    axum::serve(listener, router(Seed::sample()))
        .await
        .expect("server failed");
}
