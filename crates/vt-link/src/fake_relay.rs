//! An in-process console-bridge relay for tests, built from `console-proto`. It takes CLI
//! clients only and plays one phone session whose serial port is a scripted device, so the
//! relay transport and every layer above it run with no relay, phone or adapter.

use console_proto::util::token_eq;
use console_proto::{
    Attach, Attached, Frame, Hello, Status, Welcome, code, read_frame, ty, write_frame,
};
use std::io;
use std::net::SocketAddr;
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Runtime;

/// The phone's serial port: takes the bytes a client wrote, returns the chunks it answers
/// with, or a message that ends the phone (`phone_gone`).
pub type Device = Box<dyn FnMut(&[u8]) -> Result<Vec<Vec<u8>>, String> + Send>;

#[derive(Debug, Clone)]
pub struct FakeRelayConfig {
    pub token: String,
    pub session_id: String,
    pub session_name: String,
    /// Send a PING ahead of every device reply, to test that the client answers it.
    pub ping_before_reply: bool,
    /// DATA the phone sends unasked right after an attach, as a sensor stream does.
    pub after_attach: Vec<Vec<u8>>,
    /// DATA the phone then sends again and again, as fast as the link takes it, until it fails.
    pub endless: Option<Vec<u8>>,
}

impl Default for FakeRelayConfig {
    fn default() -> Self {
        FakeRelayConfig {
            token: "0".repeat(64),
            session_id: "s-1".into(),
            session_name: "pixel-obd".into(),
            ping_before_reply: false,
            after_attach: Vec::new(),
            endless: None,
        }
    }
}

/// What the relay received, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Hello {
        role: String,
        client: Option<String>,
        token_ok: bool,
    },
    Attach(Attach),
    Data(Vec<u8>),
    Ping,
    Pong,
    Detach,
    Other(u8),
}

pub struct FakeRelay {
    addr: SocketAddr,
    seen: Mutex<std_mpsc::Receiver<Seen>>,
    _runtime: Runtime,
}

impl FakeRelay {
    pub fn start(config: FakeRelayConfig, device: Device) -> io::Result<FakeRelay> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0"))?;
        let addr = listener.local_addr()?;
        let (tx, rx) = std_mpsc::channel();
        let device = Arc::new(Mutex::new(device));
        runtime.spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, config.clone(), device.clone(), tx.clone()));
            }
        });
        Ok(FakeRelay {
            addr,
            seen: Mutex::new(rx),
            _runtime: runtime,
        })
    }

    pub fn addr(&self) -> String {
        self.addr.to_string()
    }

    /// Waits for the next received item that matches, up to `timeout`; false if none came.
    pub fn wait_for(&self, timeout: Duration, mut wanted: impl FnMut(&Seen) -> bool) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        let rx = self.seen.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            let wait = deadline.saturating_duration_since(std::time::Instant::now());
            match rx.recv_timeout(wait) {
                Ok(s) if wanted(&s) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    }
}

async fn serve(
    mut stream: TcpStream,
    config: FakeRelayConfig,
    device: Arc<Mutex<Device>>,
    seen: std_mpsc::Sender<Seen>,
) {
    let Ok(first) = read_frame(&mut stream).await else {
        return;
    };
    let hello: Hello = match (first.ty, first.parse()) {
        (ty::HELLO, Ok(h)) => h,
        _ => {
            let _ = write_frame(&mut stream, &Frame::error(code::BAD_FRAME, "HELLO first")).await;
            return;
        }
    };
    let token_ok = hello.role == "cli" && token_eq(&hello.token, &config.token);
    let _ = seen.send(Seen::Hello {
        role: hello.role.clone(),
        client: hello.client.clone(),
        token_ok,
    });
    if !token_ok {
        let _ = write_frame(&mut stream, &Frame::error(code::AUTH, "bad token")).await;
        return;
    }
    let welcome = Welcome {
        session: None,
        relay_version: "fake".into(),
    };
    if write_frame(&mut stream, &Frame::json(ty::WELCOME, &welcome))
        .await
        .is_err()
    {
        return;
    }
    while let Ok(f) = read_frame(&mut stream).await {
        let mut replies = Vec::new();
        let mut endless = None;
        match f.ty {
            ty::ATTACH => {
                let Ok(a) = f.parse::<Attach>() else { return };
                let _ = seen.send(Seen::Attach(a.clone()));
                if a.session == config.session_id || a.session == config.session_name {
                    let attached = Attached {
                        session: config.session_id.clone(),
                        write: a.write,
                    };
                    replies.push(Frame::json(ty::ATTACHED, &attached));
                    let mut status = Status::none();
                    status.usb = "connected".into();
                    replies.push(Frame::json(ty::STATUS, &status));
                    if a.replay {
                        replies.push(Frame::data(Vec::new()));
                    }
                    replies.extend(config.after_attach.iter().cloned().map(Frame::data));
                    endless = config.endless.clone();
                } else {
                    replies.push(Frame::error(code::NO_SESSION, "no such session"));
                }
            }
            ty::DATA => {
                let _ = seen.send(Seen::Data(f.payload.clone()));
                let answer = {
                    let mut d = device.lock().unwrap_or_else(|p| p.into_inner());
                    (d)(&f.payload)
                };
                match answer {
                    Ok(chunks) => {
                        if config.ping_before_reply && !chunks.is_empty() {
                            replies.push(Frame::empty(ty::PING));
                        }
                        replies.extend(chunks.into_iter().map(Frame::data));
                    }
                    Err(m) => replies.push(Frame::error(code::PHONE_GONE, &m)),
                }
            }
            ty::PING => {
                let _ = seen.send(Seen::Ping);
                replies.push(Frame::empty(ty::PONG));
            }
            ty::PONG => {
                let _ = seen.send(Seen::Pong);
            }
            ty::DETACH => {
                let _ = seen.send(Seen::Detach);
            }
            t => {
                let _ = seen.send(Seen::Other(t));
            }
        }
        for r in replies {
            if write_frame(&mut stream, &r).await.is_err() {
                return;
            }
        }
        if let Some(chunk) = endless {
            while write_frame(&mut stream, &Frame::data(chunk.clone()))
                .await
                .is_ok()
            {}
            return;
        }
    }
}

/// A device that plays a recording, as the replay transport does, behind the fake relay.
pub fn script_device(mut script: crate::replay::ReplayScript) -> Device {
    Box::new(move |bytes| script.host_wrote(bytes).map_err(|e| e.to_string()))
}
