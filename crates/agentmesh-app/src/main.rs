use std::process;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Err(err) = agentmesh_app::cli::run_cli_from_args(&args).await {
        eprintln!("agentmesh error: {err}");
        process::exit(1);
    }
}
