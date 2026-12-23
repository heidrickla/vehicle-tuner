//! vt-dash: serves the dashboard.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use vt_dash::app::{App, Config};
use vt_dash::web::{Access, router};

const USAGE: &str = "usage: vt-dash [options]
  --data DIR         vehicle profiles, saved reads and the as-built map (default data/source)
  --state DIR        what the dashboard keeps: voltage history, backups, changes, new reads
                     (default: dashboard, inside the data folder)
  --adapter ADDRESS  the adapter offered on the page: relay:HOST[:PORT]/SESSION, tcp:HOST:PORT
                     or serial:PORT[@BAUD]
  --token-file FILE  relay CLI token (default ~/.console-bridge/cli-token)
  --bind ADDRESS     where to serve (default 127.0.0.1:7320). Anything wider than this computer
                     needs the access key in the link printed at the start
With no adapter it shows the saved reads, and a simulated vehicle to try settings on.";

#[derive(Debug)]
struct Args {
    data: PathBuf,
    state: Option<PathBuf>,
    adapter: Option<String>,
    token_file: Option<PathBuf>,
    bind: SocketAddr,
}

fn parse_args(raw: &[String]) -> Result<Args, String> {
    let mut a = Args {
        data: "data/source".into(),
        state: None,
        adapter: None,
        token_file: None,
        bind: SocketAddr::from(([127, 0, 0, 1], 7320)),
    };
    let mut it = raw.iter();
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--data" => a.data = value()?.into(),
            "--state" => a.state = Some(value()?.into()),
            "--adapter" => {
                let v = value()?;
                vt_link::Address::parse(&v)?;
                a.adapter = Some(v);
            }
            "--token-file" => a.token_file = Some(value()?.into()),
            "--bind" => {
                let v = value()?;
                a.bind = v
                    .parse()
                    .map_err(|_| format!("--bind takes an IP address and port, not {v:?}"))?;
            }
            "-h" | "--help" => return Err(String::new()),
            s => return Err(format!("unknown argument {s}")),
        }
    }
    Ok(a)
}

/// The access key, made once and kept in the state folder, readable by its owner alone.
fn access_key(state: &Path) -> Result<String, String> {
    let path = state.join("access-key");
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    match std::fs::read_to_string(&path) {
        Ok(k) if k.trim().len() >= 32 => return Ok(k.trim().to_string()),
        Ok(_) => return Err(format!("{} is too short to be a key", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(fail(e)),
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    let key = vt_link::replay::to_hex(&bytes);
    std::fs::create_dir_all(state).map_err(fail)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut f = options.open(&path).map_err(fail)?;
    std::io::Write::write_all(&mut f, key.as_bytes()).map_err(fail)?;
    Ok(key)
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&raw) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("vt-dash: {e}");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match serve(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("vt-dash: {e}");
            ExitCode::from(1)
        }
    }
}

fn serve(args: Args) -> Result<(), String> {
    let state = args.state.unwrap_or_else(|| args.data.join("dashboard"));
    let app = App::load(Config {
        data: args.data,
        state: state.clone(),
        adapter: args.adapter,
        token_file: args.token_file,
        shared: !args.bind.ip().is_loopback(),
        pace: Duration::from_millis(15),
        interval: Duration::from_millis(700),
    })?;
    for n in &app.notes {
        eprintln!("vt-dash: {n}");
    }
    let (access, fragment) = if args.bind.ip().is_loopback() {
        (Access::ThisComputer, String::new())
    } else {
        let key = access_key(&state)?;
        let fragment = format!("#key={key}");
        (Access::Key(key.into()), fragment)
    };
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(args.bind)
            .await
            .map_err(|e| format!("cannot serve on {}: {e}", args.bind))?;
        let at = listener.local_addr().map_err(|e| e.to_string())?;
        println!("dashboard: http://{at}/{fragment}");
        axum::serve(listener, router(Arc::new(app), access))
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .map_err(|e| e.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &[&str]) -> Result<Args, String> {
        parse_args(&s.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn arguments_parse() {
        let a = args(&[
            "--adapter",
            "relay:192.0.2.10/pixel-obd",
            "--bind",
            "0.0.0.0:7320",
        ])
        .unwrap();
        assert_eq!(a.adapter.as_deref(), Some("relay:192.0.2.10/pixel-obd"));
        assert!(!a.bind.ip().is_loopback());
        assert!(args(&[]).unwrap().bind.ip().is_loopback());
        assert!(args(&["--adapter", "nonsense"]).is_err());
        assert!(args(&["--bind", "7320"]).is_err());
        assert!(args(&["--data"]).is_err());
        assert!(args(&["extra"]).is_err());
    }
}
