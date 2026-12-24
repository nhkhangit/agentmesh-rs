//! Packaged CLI Parser, Doctor Diagnostics, Subcommand Runner & Server Boot.

use std::io::{self, BufReader, BufWriter};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use serde_json::json;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use agentmesh_core::kernel::config::MeshConfig;
use agentmesh_core::mcp::policy::ChatbotProfile;
use agentmesh_core::runtime::AgentMeshRuntime;
use agentmesh_sdk::EmbeddedAgentMesh;

use crate::http::{build_app_router, openapi_spec};

pub async fn run_cli_from_args(args: &[String]) -> Result<(), String> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    let cmd = args.get(1).map(String::as_str).unwrap_or("serve");
    let demo = args.iter().any(|a| a == "--demo") || cmd == "demo";
    let open_browser = args.iter().any(|a| a == "--open");
    let port = parse_u16_flag(args, "--port").unwrap_or(8090);
    let host = parse_str_flag(args, "--host").unwrap_or_else(|| "127.0.0.1".into());
    let data_dir = parse_str_flag(args, "--data-dir");

    let mut cfg = MeshConfig::load_layered(None).map_err(|e| e.to_string())?;
    cfg.bind_host = host.clone();
    cfg.port = port;
    cfg.demo_mode = demo;
    if let Some(d) = data_dir {
        cfg.data_dir = Some(d);
    }

    match cmd {
        "serve" | "demo" => {
            let rt = Arc::new(AgentMeshRuntime::build(cfg).map_err(|e| e.to_string())?);
            let addr: SocketAddr = format!("{host}:{port}")
                .parse()
                .map_err(|e| format!("invalid bind address: {e}"))?;
            let listener = TcpListener::bind(addr)
                .await
                .map_err(|e| format!("failed to bind {addr}: {e}"))?;
            println!(
                "AgentMesh-RS v{} listening on http://{addr} (50 features · {} MCP tools · demo={})",
                agentmesh_core::VERSION,
                rt.mcp.list_tools().len(),
                rt.config.get().demo_mode
            );
            if open_browser {
                let url = format!("http://127.0.0.1:{port}");
                let _ = open_in_browser(&url);
            }
            let app = build_app_router(rt);
            axum::serve(listener, app)
                .await
                .map_err(|e| format!("server exited: {e}"))
        }
        "mcp-stdio" => {
            let profile = match parse_str_flag(args, "--profile").as_deref() {
                Some("readonly-analyst") => ChatbotProfile::ReadonlyAnalyst,
                Some("ops-copilot") => ChatbotProfile::OpsCopilot,
                _ => ChatbotProfile::CtoAdmin,
            };
            cfg.demo_mode = true;
            let rt = AgentMeshRuntime::build(cfg).map_err(|e| e.to_string())?;
            let stdin = io::stdin();
            let stdout = io::stdout();
            rt.mcp
                .serve_stdio(
                    &rt.default_tenant,
                    profile,
                    BufReader::new(stdin.lock()),
                    BufWriter::new(stdout.lock()),
                )
                .map_err(|e| format!("stdio error: {e}"))?;
            Ok(())
        }
        "doctor" => {
            let rt = AgentMeshRuntime::build(cfg).map_err(|e| e.to_string())?;
            let (valid, entries) = rt.audit.verify_chain();
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "healthy",
                    "version": agentmesh_core::VERSION,
                    "features_enabled": rt.registry.enabled_count(),
                    "adapters_registered": rt.adapters.list_metadata().len(),
                    "mcp_tools": rt.mcp.list_tools().len(),
                    "audit_chain_intact": valid,
                    "audit_entries": entries,
                }))
                .unwrap_or_default()
            );
            Ok(())
        }
        "status" => {
            println!("agentmesh-rs v{}", agentmesh_core::VERSION);
            Ok(())
        }
        "call" => {
            let prompt = args.get(2).cloned().unwrap_or_else(|| {
                "Check order ORD-1001 SLA policy and recommend Nova Retail upgrade".into()
            });
            let mesh = EmbeddedAgentMesh::boot(true).map_err(|e| e.to_string())?;
            let res = mesh.ask_agents(&prompt).map_err(|e| e.to_string())?;
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            Ok(())
        }
        "benchmark" => {
            let iters = parse_u16_flag(args, "--iters").unwrap_or(500) as usize;
            let rt = AgentMeshRuntime::build(cfg).map_err(|e| e.to_string())?;
            let t_a2a = Instant::now();
            for i in 0..iters {
                let _ = rt.a2a.router.dispatch(
                    &rt.default_tenant,
                    "Check order ORD-1001 SLA and Nova Retail upgrade",
                    Some(&format!("bench-{i}")),
                    None,
                );
            }
            let a2a_ms = t_a2a.elapsed().as_secs_f64() * 1000.0;

            let t_mcp = Instant::now();
            for _ in 0..iters {
                let _ = rt.mcp.handle_single(
                    &rt.default_tenant,
                    ChatbotProfile::CtoAdmin,
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "tools/call",
                        "params": { "name": "erp_lookup_order", "arguments": { "order_id": "ORD-1001" } }
                    }),
                );
            }
            let mcp_ms = t_mcp.elapsed().as_secs_f64() * 1000.0;

            let out = json!({
                "version": agentmesh_core::VERSION,
                "iterations": iters,
                "a2a_total_ms": (a2a_ms * 100.0).round() / 100.0,
                "a2a_avg_ms": ((a2a_ms / iters as f64) * 1000.0).round() / 1000.0,
                "a2a_ops_per_sec": (iters as f64 / (a2a_ms / 1000.0).max(0.0001)).round(),
                "mcp_total_ms": (mcp_ms * 100.0).round() / 100.0,
                "mcp_avg_ms": ((mcp_ms / iters as f64) * 1000.0).round() / 1000.0,
                "mcp_ops_per_sec": (iters as f64 / (mcp_ms / 1000.0).max(0.0001)).round()
            });
            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
            Ok(())
        }
        "export-openapi" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&openapi_spec()).unwrap_or_default()
            );
            Ok(())
        }
        "--version" | "-V" | "version" => {
            println!("agentmesh v{}", agentmesh_core::VERSION);
            Ok(())
        }
        "--help" | "-h" | "help" => {
            println!(
                "AgentMesh-RS v{} CLI\n\nCommands:\n  serve [--host 127.0.0.1] [--port 8090] [--data-dir PATH] [--demo] [--open]\n  mcp-stdio [--profile cto-admin|ops-copilot|readonly-analyst]\n  doctor\n  call \"<prompt>\"\n  benchmark [--iters 500]\n  export-openapi\n  version",
                agentmesh_core::VERSION
            );
            Ok(())
        }
        other => Err(format!("unknown command '{other}'. Run `agentmesh help`.")),
    }
}

fn parse_u16_flag(args: &[String], flag: &str) -> Option<u16> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].parse::<u16>().ok())
}

fn parse_str_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn open_in_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
    }
    Ok(())
}
