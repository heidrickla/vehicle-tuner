//! The adapter link, bottom layer of the diagnostic core.
//!
//! | Module | Holds |
//! |---|---|
//! | `transport` | the byte-stream trait, TCP and serial transports, transport addresses |
//! | `relay` | the console-bridge relay transport (a phone session) |
//! | `replay` | the recording format, the recorder and the replay transport |
//! | `guard` | the read-only guard every outgoing line passes |
//! | `elm` | the STN/ELM command layer |
//! | `isotp` | ISO 15765-2 reassembly |
//! | `queue` | the byte-bounded queue between a stream's reader and its consumer |
//! | `fake_relay` | an in-process relay for tests |
//!
//! Nothing in this crate can write to a real vehicle until a write is proven: see `guard`.

pub mod elm;
#[doc(hidden)]
pub mod fake_relay;
pub mod guard;
pub mod isotp;
pub mod queue;
pub mod relay;
pub mod replay;
pub mod transport;

pub use elm::{AdapterIdentity, Exchange, Link, LinkError, Reply, Reset, Target, Timeouts};
pub use guard::{Approved, PROVEN_WRITES, ProvenWrite, ReadOnlyGuard, Refusal};
pub use transport::{Address, Transport};

use std::io;
use std::path::Path;
use std::time::Duration;

/// Opens the transport an address names. `token_file` is the relay's CLI token file, read here
/// and never kept or printed.
pub fn open(address: &Address, token_file: Option<&Path>) -> io::Result<Box<dyn Transport>> {
    Ok(match address {
        Address::Tcp(addr) => Box::new(transport::TcpTransport::connect(
            addr,
            Duration::from_secs(10),
        )?),
        Address::Serial { path, baud } => Box::new(transport::SerialTransport::open(path, *baud)?),
        Address::Relay { addr, session } => {
            let path = match token_file {
                Some(p) => p.to_path_buf(),
                None => relay::default_token_path().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::NotFound,
                        "no home directory for the CLI token",
                    )
                })?,
            };
            let token = relay::read_token(&path)?;
            Box::new(relay::RelayTransport::connect(
                addr,
                session,
                &token,
                relay::RelayOptions::default(),
            )?)
        }
        Address::Replay(path) => Box::new(replay::ReplayTransport::from_file(path)?),
    })
}
