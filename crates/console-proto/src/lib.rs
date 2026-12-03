//! Frame format of the console-bridge wire protocol (docs/protocol.md).

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fmt;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub mod util;

pub const MAX_PAYLOAD: usize = 65536;
pub const HEADER_LEN: usize = 5;

/// Frame type bytes.
pub mod ty {
    pub const HELLO: u8 = 0x01;
    pub const WELCOME: u8 = 0x02;
    pub const ERROR: u8 = 0x03;
    pub const DATA: u8 = 0x10;
    pub const LINE: u8 = 0x11;
    pub const BREAK: u8 = 0x12;
    pub const STATUS: u8 = 0x20;
    pub const LIST: u8 = 0x30;
    pub const SESSIONS: u8 = 0x31;
    pub const ATTACH: u8 = 0x32;
    pub const ATTACHED: u8 = 0x33;
    pub const DETACH: u8 = 0x34;
    pub const PING: u8 = 0x40;
    pub const PONG: u8 = 0x41;
    pub const PAIR: u8 = 0x50;
    pub const PAIRED: u8 = 0x51;

    pub fn is_known(t: u8) -> bool {
        matches!(
            t,
            HELLO
                | WELCOME
                | ERROR
                | DATA
                | LINE
                | BREAK
                | STATUS
                | LIST
                | SESSIONS
                | ATTACH
                | ATTACHED
                | DETACH
                | PING
                | PONG
                | PAIR
                | PAIRED
        )
    }
}

/// Error codes carried by `ERROR` frames.
pub mod code {
    pub const AUTH: &str = "auth";
    pub const BAD_FRAME: &str = "bad_frame";
    pub const TOO_LARGE: &str = "too_large";
    pub const UNKNOWN_TYPE: &str = "unknown_type";
    pub const NO_SESSION: &str = "no_session";
    pub const WRITER_BUSY: &str = "writer_busy";
    pub const NOT_WRITER: &str = "not_writer";
    pub const PAUSED: &str = "paused";
    pub const PHONE_GONE: &str = "phone_gone";
    pub const BAD_LINE: &str = "bad_line";
    pub const BAD_BREAK: &str = "bad_break";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub ty: u8,
    pub payload: Vec<u8>,
}

#[derive(Debug)]
pub enum FrameError {
    Io(std::io::Error),
    /// The declared payload length exceeds `MAX_PAYLOAD`; the payload was not read.
    TooLarge(u32),
    /// The type byte is not in the protocol; the payload was not read.
    UnknownType(u8),
    Json(serde_json::Error),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Io(e) => write!(f, "io: {e}"),
            FrameError::TooLarge(n) => write!(f, "payload of {n} bytes exceeds {MAX_PAYLOAD}"),
            FrameError::UnknownType(t) => write!(f, "unknown frame type 0x{t:02x}"),
            FrameError::Json(e) => write!(f, "json: {e}"),
        }
    }
}

impl std::error::Error for FrameError {}

impl From<std::io::Error> for FrameError {
    fn from(e: std::io::Error) -> Self {
        FrameError::Io(e)
    }
}

impl From<serde_json::Error> for FrameError {
    fn from(e: serde_json::Error) -> Self {
        FrameError::Json(e)
    }
}

impl Frame {
    pub fn new(ty: u8, payload: impl Into<Vec<u8>>) -> Self {
        Frame {
            ty,
            payload: payload.into(),
        }
    }

    pub fn empty(ty: u8) -> Self {
        Frame::new(ty, Vec::new())
    }

    pub fn data(bytes: impl Into<Vec<u8>>) -> Self {
        Frame::new(ty::DATA, bytes)
    }

    pub fn json<T: Serialize>(ty: u8, value: &T) -> Self {
        // Serialising the protocol's own structs cannot fail.
        Frame::new(ty, serde_json::to_vec(value).unwrap_or_default())
    }

    pub fn error(code: &str, message: &str) -> Self {
        Frame::json(
            ty::ERROR,
            &ErrorMsg {
                code: code.to_string(),
                message: message.to_string(),
            },
        )
    }

    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, FrameError> {
        Ok(serde_json::from_slice(&self.payload)?)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.payload.len());
        out.push(self.ty);
        out.extend_from_slice(&(self.payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.payload);
        out
    }
}

/// Reads one frame. A clean end of stream before the first byte is `Io(UnexpectedEof)`.
pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Frame, FrameError> {
    let mut header = [0u8; HEADER_LEN];
    r.read_exact(&mut header).await?;
    let t = header[0];
    let len = u32::from_be_bytes([header[1], header[2], header[3], header[4]]);
    if !ty::is_known(t) {
        return Err(FrameError::UnknownType(t));
    }
    if len as usize > MAX_PAYLOAD {
        return Err(FrameError::TooLarge(len));
    }
    let mut payload = vec![0u8; len as usize];
    r.read_exact(&mut payload).await?;
    Ok(Frame { ty: t, payload })
}

/// Writes one frame as a single write so concurrent writers on one socket cannot interleave it.
pub async fn write_frame<W: AsyncWrite + Unpin>(w: &mut W, f: &Frame) -> Result<(), FrameError> {
    if f.payload.len() > MAX_PAYLOAD {
        return Err(FrameError::TooLarge(f.payload.len() as u32));
    }
    w.write_all(&f.encode()).await?;
    w.flush().await?;
    Ok(())
}

/// Splits bytes into DATA-sized pieces.
pub fn data_frames(bytes: &[u8]) -> impl Iterator<Item = Frame> + '_ {
    bytes.chunks(MAX_PAYLOAD).map(Frame::data)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Hello {
    pub role: String,
    pub token: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub client: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Welcome {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    pub relay_version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErrorMsg {
    pub code: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Line {
    pub baud: u32,
    #[serde(default = "default_data_bits")]
    pub data_bits: u8,
    #[serde(default = "default_parity")]
    pub parity: String,
    #[serde(default = "default_stop_bits")]
    pub stop_bits: u8,
}

fn default_data_bits() -> u8 {
    8
}
fn default_parity() -> String {
    "none".into()
}
fn default_stop_bits() -> u8 {
    1
}

impl Line {
    pub fn validate(&self) -> Result<(), String> {
        if self.baud == 0 || self.baud > 4_000_000 {
            return Err(format!("baud {} out of range", self.baud));
        }
        if !(5..=8).contains(&self.data_bits) {
            return Err(format!("data_bits {} must be 5 to 8", self.data_bits));
        }
        if !matches!(self.parity.as_str(), "none" | "even" | "odd") {
            return Err(format!("parity {} must be none, even or odd", self.parity));
        }
        if !matches!(self.stop_bits, 1 | 2) {
            return Err(format!("stop_bits {} must be 1 or 2", self.stop_bits));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Break {
    pub ms: u32,
}

impl Break {
    pub fn validate(&self) -> Result<(), String> {
        if (50..=2000).contains(&self.ms) {
            Ok(())
        } else {
            Err(format!("ms {} must be 50 to 2000", self.ms))
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Status {
    pub usb: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
}

impl Status {
    pub fn none() -> Self {
        Status {
            usb: "none".into(),
            driver: None,
            vid: None,
            pid: None,
            paused: false,
            line: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionInfo {
    pub session: String,
    pub name: String,
    pub connected_at: String,
    pub idle_ms: u64,
    pub writer: bool,
    #[serde(default)]
    pub phone_connected: bool,
    #[serde(default)]
    pub status: Option<Status>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Sessions {
    pub sessions: Vec<SessionInfo>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attach {
    pub session: String,
    #[serde(default)]
    pub write: bool,
    #[serde(default)]
    pub replay: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attached {
    pub session: String,
    pub write: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pair {
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Paired {
    pub name: String,
    pub token: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncWriteExt, duplex};

    #[tokio::test]
    async fn round_trip_every_known_type() {
        for t in [
            ty::HELLO,
            ty::WELCOME,
            ty::ERROR,
            ty::DATA,
            ty::LINE,
            ty::BREAK,
            ty::STATUS,
            ty::LIST,
            ty::SESSIONS,
            ty::ATTACH,
            ty::ATTACHED,
            ty::DETACH,
            ty::PING,
            ty::PONG,
            ty::PAIR,
            ty::PAIRED,
        ] {
            let (mut a, mut b) = duplex(1 << 20);
            let f = Frame::new(t, b"{\"x\":1}".to_vec());
            write_frame(&mut a, &f).await.unwrap();
            assert_eq!(read_frame(&mut b).await.unwrap(), f);
        }
    }

    #[tokio::test]
    async fn round_trip_empty_and_max_payload() {
        let (mut a, mut b) = duplex(1 << 20);
        write_frame(&mut a, &Frame::empty(ty::PING)).await.unwrap();
        let big = Frame::data(vec![0xAB; MAX_PAYLOAD]);
        write_frame(&mut a, &big).await.unwrap();
        assert_eq!(read_frame(&mut b).await.unwrap(), Frame::empty(ty::PING));
        assert_eq!(read_frame(&mut b).await.unwrap(), big);
    }

    #[test]
    fn encode_layout_is_type_length_payload() {
        let bytes = Frame::data(b"hi".to_vec()).encode();
        assert_eq!(bytes, vec![0x10, 0, 0, 0, 2, b'h', b'i']);
    }

    #[tokio::test]
    async fn partial_reads_reassemble() {
        let (mut a, mut b) = duplex(64);
        let encoded = Frame::data(b"hello world".to_vec()).encode();
        let writer = tokio::spawn(async move {
            for byte in encoded {
                a.write_all(&[byte]).await.unwrap();
                tokio::task::yield_now().await;
            }
        });
        let f = read_frame(&mut b).await.unwrap();
        assert_eq!(f.payload, b"hello world");
        writer.await.unwrap();
    }

    #[tokio::test]
    async fn two_frames_in_one_write() {
        let (mut a, mut b) = duplex(1024);
        let mut both = Frame::data(b"a".to_vec()).encode();
        both.extend(Frame::empty(ty::PONG).encode());
        a.write_all(&both).await.unwrap();
        assert_eq!(read_frame(&mut b).await.unwrap().payload, b"a");
        assert_eq!(read_frame(&mut b).await.unwrap().ty, ty::PONG);
    }

    #[tokio::test]
    async fn oversize_length_is_refused_before_reading_payload() {
        let (mut a, mut b) = duplex(1024);
        let mut header = vec![ty::DATA];
        header.extend_from_slice(&((MAX_PAYLOAD as u32) + 1).to_be_bytes());
        a.write_all(&header).await.unwrap();
        let r = tokio::time::timeout(std::time::Duration::from_secs(1), read_frame(&mut b)).await;
        match r {
            Ok(Err(FrameError::TooLarge(n))) => assert_eq!(n as usize, MAX_PAYLOAD + 1),
            other => panic!("expected TooLarge, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn oversize_write_is_refused() {
        // A Vec never blocks, so a missing guard fails the assertions instead of hanging.
        let mut sink: Vec<u8> = Vec::new();
        let f = Frame::data(vec![0; MAX_PAYLOAD + 1]);
        assert!(matches!(
            write_frame(&mut sink, &f).await,
            Err(FrameError::TooLarge(_))
        ));
        assert!(sink.is_empty());
    }

    #[tokio::test]
    async fn unknown_type_is_refused() {
        let (mut a, mut b) = duplex(1024);
        a.write_all(&[0x77, 0, 0, 0, 0]).await.unwrap();
        assert!(matches!(
            read_frame(&mut b).await,
            Err(FrameError::UnknownType(0x77))
        ));
    }

    #[tokio::test]
    async fn truncated_stream_is_an_io_error() {
        let (mut a, mut b) = duplex(1024);
        a.write_all(&[ty::DATA, 0, 0, 0, 9, 1, 2]).await.unwrap();
        drop(a);
        assert!(matches!(read_frame(&mut b).await, Err(FrameError::Io(_))));
    }

    #[test]
    fn data_frames_split_at_the_limit() {
        let bytes = vec![1u8; MAX_PAYLOAD * 2 + 10];
        let sizes: Vec<usize> = data_frames(&bytes).map(|f| f.payload.len()).collect();
        assert_eq!(sizes, vec![MAX_PAYLOAD, MAX_PAYLOAD, 10]);
    }

    #[test]
    fn json_payloads_ignore_unknown_fields_and_apply_defaults() {
        let f = Frame::new(
            ty::STATUS,
            br#"{"usb":"connected","driver":"FTDI","vid":1027,"future":true}"#.to_vec(),
        );
        let s: Status = f.parse().unwrap();
        assert_eq!(s.usb, "connected");
        assert_eq!(s.vid, Some(1027));
        assert!(!s.paused);
        let l: Line = serde_json::from_str(r#"{"baud":9600}"#).unwrap();
        assert_eq!(
            (l.data_bits, l.parity.as_str(), l.stop_bits),
            (8, "none", 1)
        );
    }

    #[test]
    fn hello_carries_both_roles() {
        let h: Hello = serde_json::from_str(
            r#"{"role":"phone","token":"ab","name":"pixel","app_version":"1.0.0"}"#,
        )
        .unwrap();
        assert_eq!(h.name.as_deref(), Some("pixel"));
        let c: Hello =
            serde_json::from_str(r#"{"role":"cli","token":"cd","client":"swcon 0.1.0"}"#).unwrap();
        assert_eq!(c.client.as_deref(), Some("swcon 0.1.0"));
    }

    #[test]
    fn line_and_break_validation() {
        let ok = Line {
            baud: 9600,
            data_bits: 8,
            parity: "none".into(),
            stop_bits: 1,
        };
        assert!(ok.validate().is_ok());
        assert!(
            Line {
                baud: 0,
                ..ok.clone()
            }
            .validate()
            .is_err()
        );
        assert!(
            Line {
                parity: "mark".into(),
                ..ok.clone()
            }
            .validate()
            .is_err()
        );
        assert!(
            Line {
                data_bits: 9,
                ..ok.clone()
            }
            .validate()
            .is_err()
        );
        assert!(Line { stop_bits: 3, ..ok }.validate().is_err());
        assert!(Break { ms: 49 }.validate().is_err());
        assert!(Break { ms: 50 }.validate().is_ok());
        assert!(Break { ms: 2000 }.validate().is_ok());
        assert!(Break { ms: 2001 }.validate().is_err());
    }
}
