//! Ford's factory as-built file (`.ab`) for one VIN: XML holding the vehicle data line, the
//! PCM lines, every module line and the identifiers each module reported.
//!
//! Each line is the hex of its CODE elements joined; the last byte is the checksum.

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::reader::Reader;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryFile {
    pub vin: String,
    pub lines: Vec<Line>,
    pub nodes: Vec<Node>,
    pub errors: Vec<FileError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineId {
    /// The VEHICLE_DATA line, labelled "".
    Vehicle,
    /// A PCM_MODULE line, labelled "PCM n".
    Pcm(u8),
    /// A module line such as "726-12-01". Block and line are the label's digits read as hex,
    /// which is how they enter the checksum (block 10 adds 0x10).
    Module { module: u16, block: u8, line: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub id: LineId,
    /// The CODE elements as written, empty ones included.
    pub codes: Vec<String>,
    pub data: Vec<u8>,
    pub checksum: u8,
}

/// The identifiers one module reported, in file order: (DID such as "F113", value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub module: String,
    pub dids: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    pub code: String,
    pub message: String,
}

impl LineId {
    fn from_label(label: &str) -> Result<LineId, String> {
        if label.is_empty() {
            return Ok(LineId::Vehicle);
        }
        if let Some(n) = label.strip_prefix("PCM ") {
            return n
                .parse()
                .map(LineId::Pcm)
                .map_err(|_| format!("PCM label {label:?}"));
        }
        let parts: Vec<&str> = label.split('-').collect();
        let hex = |s: &str, width: usize| {
            (s.len() == width && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .then(|| u16::from_str_radix(s, 16).ok())
                .flatten()
        };
        match parts.as_slice() {
            [m, b, l] => match (hex(m, 3), hex(b, 2), hex(l, 2)) {
                (Some(module), Some(block), Some(line)) => Ok(LineId::Module {
                    module,
                    block: block as u8,
                    line: line as u8,
                }),
                _ => Err(format!("line label {label:?}")),
            },
            _ => Err(format!("line label {label:?}")),
        }
    }
}

impl Line {
    /// The module prefix as the map writes it ("726", "7D0"), for module lines only.
    pub fn module(&self) -> Option<String> {
        match self.id {
            LineId::Module { module, .. } => Some(format!("{module:03X}")),
            _ => None,
        }
    }

    /// The data bytes as uppercase hex digits; nibble i of the map is character i.
    pub fn digits(&self) -> String {
        self.data.iter().map(|b| format!("{b:02X}")).collect()
    }

    /// The checksum the line should carry. Module lines follow protocol.md: the low byte of the
    /// sum of the module id's two bytes, block, line and data. The PCM and vehicle data lines
    /// have no module id; the offsets used for them are the ones every line of this file fits.
    pub fn expected_checksum(&self) -> u8 {
        let header: u32 = match self.id {
            LineId::Vehicle => 0,
            LineId::Pcm(n) => 0x10 + u32::from(n),
            LineId::Module {
                module,
                block,
                line,
            } => {
                u32::from(module >> 8)
                    + u32::from(module & 0xFF)
                    + u32::from(block)
                    + u32::from(line)
            }
        };
        let sum = self.data.iter().map(|&b| u32::from(b)).sum::<u32>() + header;
        (sum & 0xFF) as u8
    }

    pub fn checksum_ok(&self) -> bool {
        self.expected_checksum() == self.checksum
    }
}

impl FactoryFile {
    pub fn line(&self, label: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.label == label)
    }

    pub fn node(&self, module: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.module == module)
    }

    /// Model year from VIN position 10 (letters run from 2010, skipping I, O, Q, U and Z).
    pub fn model_year(&self) -> Option<u16> {
        const CODES: &str = "ABCDEFGHJKLMNPRSTVWXY";
        let c = self.vin.chars().nth(9)?;
        CODES.find(c).map(|i| 2010 + i as u16)
    }
}

impl Node {
    pub fn did(&self, did: &str) -> Option<&str> {
        self.dids
            .iter()
            .find(|(d, _)| d == did)
            .map(|(_, v)| v.as_str())
    }
}

/// Where the reader is inside the document; text goes to whatever the innermost element is.
enum Open {
    Vin,
    Code,
    NodeId,
    Did,
    ErrorCode,
    ErrorMsg,
    Other,
}

pub fn parse(xml: &str) -> Result<FactoryFile, String> {
    let mut reader = Reader::from_str(xml);
    let mut file = FactoryFile {
        vin: String::new(),
        lines: Vec::new(),
        nodes: Vec::new(),
        errors: Vec::new(),
    };
    let mut stack: Vec<Open> = Vec::new();
    // The DATA element being read: its label and CODE texts.
    let mut data: Option<(String, Vec<String>)> = None;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                let in_node = matches!(stack.last(), Some(Open::NodeId));
                stack.push(open(&e, in_node, &mut file, &mut data)?);
            }
            Event::Empty(e) => {
                let in_node = matches!(stack.last(), Some(Open::NodeId));
                open(&e, in_node, &mut file, &mut data)?;
                close(e.local_name().as_ref(), &mut file, &mut data)?;
            }
            Event::Text(t) => text(&t, stack.last(), &mut file, &mut data)?,
            Event::GeneralRef(_) => return Err("entity reference in the file".into()),
            Event::End(e) => {
                stack.pop();
                close(e.local_name().as_ref(), &mut file, &mut data)?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if file.vin.is_empty() {
        return Err("no VIN in the file".into());
    }
    Ok(file)
}

fn open(
    e: &BytesStart,
    in_node: bool,
    file: &mut FactoryFile,
    data: &mut Option<(String, Vec<String>)>,
) -> Result<Open, String> {
    let name = e.local_name();
    Ok(match name.as_ref() {
        "VIN" => Open::Vin,
        "DATA" => {
            let label = e
                .attributes()
                .flatten()
                .find(|a| a.key.as_ref() == "LABEL")
                .ok_or("DATA element without LABEL")?
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| e.to_string())?
                .into_owned();
            *data = Some((label, Vec::new()));
            Open::Other
        }
        "CODE" => {
            let (_, codes) = data.as_mut().ok_or("CODE outside DATA")?;
            codes.push(String::new());
            Open::Code
        }
        "NODEID" => {
            file.nodes.push(Node {
                module: String::new(),
                dids: Vec::new(),
            });
            Open::NodeId
        }
        "ERROR" => {
            file.errors.push(FileError {
                code: String::new(),
                message: String::new(),
            });
            Open::Other
        }
        "ERRORCODE" => Open::ErrorCode,
        "ERRORMSG" => Open::ErrorMsg,
        did if in_node => {
            let node = file.nodes.last_mut().ok_or("DID outside NODEID")?;
            node.dids.push((did.to_string(), String::new()));
            Open::Did
        }
        _ => Open::Other,
    })
}

fn text(
    t: &BytesText,
    at: Option<&Open>,
    file: &mut FactoryFile,
    data: &mut Option<(String, Vec<String>)>,
) -> Result<(), String> {
    let s = t.xml10_content();
    let s = s.trim();
    match at {
        Some(Open::Vin) => file.vin.push_str(s),
        Some(Open::Code) => {
            let (_, codes) = data.as_mut().ok_or("CODE outside DATA")?;
            if let Some(last) = codes.last_mut() {
                last.push_str(s);
            }
        }
        Some(Open::NodeId) => {
            if let Some(n) = file.nodes.last_mut() {
                n.module.push_str(s);
            }
        }
        Some(Open::Did) => {
            if let Some((_, v)) = file.nodes.last_mut().and_then(|n| n.dids.last_mut()) {
                v.push_str(s);
            }
        }
        Some(Open::ErrorCode) => {
            if let Some(e) = file.errors.last_mut() {
                e.code.push_str(s);
            }
        }
        Some(Open::ErrorMsg) => {
            if let Some(e) = file.errors.last_mut() {
                e.message.push_str(s);
            }
        }
        _ => {}
    }
    Ok(())
}

fn close(
    name: &str,
    file: &mut FactoryFile,
    data: &mut Option<(String, Vec<String>)>,
) -> Result<(), String> {
    if name == "DATA" {
        let (label, codes) = data.take().ok_or("DATA closed twice")?;
        file.lines.push(line(label, codes)?);
    }
    Ok(())
}

/// Builds a line from its label and CODE texts: the joined hex, last byte the checksum.
pub fn line(label: String, codes: Vec<String>) -> Result<Line, String> {
    let id = LineId::from_label(&label)?;
    let hex: String = codes.concat();
    if hex.len() < 4 || !hex.len().is_multiple_of(2) || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(format!(
            "line {label:?}: {hex:?} is not whole bytes of data and checksum"
        ));
    }
    let mut bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("line {label:?}: {e}"))?;
    let checksum = bytes.pop().ok_or("empty line")?;
    Ok(Line {
        label,
        id,
        codes,
        data: bytes,
        checksum,
    })
}
