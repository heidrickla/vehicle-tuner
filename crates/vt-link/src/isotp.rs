//! ISO 15765-2 reassembly of the raw frames the adapter prints with headers on (ATH1).
//!
//! With ATH1 the adapter still sends flow control but prints every received frame with its ID
//! and PCI byte, so the messages are rebuilt here, per CAN ID, from first and consecutive frames.
//!
//! A byte lost or doubled between the adapter and here leaves a line of whole bytes, so each
//! frame's size is held to what the protocol fixes: a single frame is its PCI byte and its stated
//! length, and a first or consecutive frame, the final one included, is 8 bytes, the final one
//! padded. Every F-150 module pads its final frame (196 of 196 short finals in the October reads).

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub id: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    Empty {
        id: u32,
    },
    SingleLength {
        id: u32,
        len: usize,
        have: usize,
    },
    FirstLength {
        id: u32,
        len: usize,
    },
    /// A consecutive frame with no first frame before it.
    Orphan {
        id: u32,
    },
    Sequence {
        id: u32,
        want: u8,
        got: u8,
    },
    /// A first or single frame while a message from the same ID was still incomplete.
    Interrupted {
        id: u32,
    },
    /// The frames ended before the message was complete.
    Incomplete {
        id: u32,
        want: usize,
        have: usize,
    },
    /// Flow control from the ECU, which only a sender receives.
    FlowControl {
        id: u32,
    },
    /// A first or consecutive frame that is not 8 bytes.
    FrameSize {
        id: u32,
        have: usize,
    },
    /// A final frame that holds exactly the rest of its message and no padding: an ECU that does
    /// not pad, or a padded frame that lost as many bytes as it had padding. The two cannot be
    /// told apart, so it is refused.
    Unpadded {
        id: u32,
        have: usize,
    },
    /// A frame from an ID other than the target's response ID, which the adapter filters to.
    Foreign {
        id: u32,
        want: u32,
    },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Empty { id } => write!(f, "{id:03X}: empty frame"),
            FrameError::SingleLength { id, len, have } => {
                write!(
                    f,
                    "{id:03X}: single frame of length {len} with {have} bytes"
                )
            }
            FrameError::FirstLength { id, len } => {
                write!(f, "{id:03X}: first frame of length {len}")
            }
            FrameError::Orphan { id } => write!(f, "{id:03X}: consecutive frame without a first"),
            FrameError::Sequence { id, want, got } => {
                write!(f, "{id:03X}: sequence {got:X}, expected {want:X}")
            }
            FrameError::Interrupted { id } => {
                write!(f, "{id:03X}: new message before the last ended")
            }
            FrameError::Incomplete { id, want, have } => {
                write!(f, "{id:03X}: message of {want} bytes ended at {have}")
            }
            FrameError::FlowControl { id } => write!(f, "{id:03X}: flow control frame"),
            FrameError::FrameSize { id, have } => {
                write!(
                    f,
                    "{id:03X}: a first or consecutive frame of {have} bytes, not 8"
                )
            }
            FrameError::Unpadded { id, have } => {
                write!(f, "{id:03X}: a final frame of {have} bytes with no padding")
            }
            FrameError::Foreign { id, want } => {
                write!(f, "{id:03X}: a frame from other than {want:03X}")
            }
        }
    }
}

impl std::error::Error for FrameError {}

struct Partial {
    want: usize,
    data: Vec<u8>,
    next_seq: u8,
}

/// The most data a CAN 2.0 frame carries, and the size of every first or consecutive frame.
pub const FRAME_BYTES: usize = 8;

/// Rebuilds messages in the order they complete. The padding of a final frame is ignored.
pub fn reassemble(frames: &[Frame]) -> Result<Vec<Message>, FrameError> {
    let mut open: BTreeMap<u32, Partial> = BTreeMap::new();
    let mut out = Vec::new();
    for f in frames {
        let id = f.id;
        let Some(&pci) = f.data.first() else {
            return Err(FrameError::Empty { id });
        };
        match pci >> 4 {
            0 => {
                if open.contains_key(&id) {
                    return Err(FrameError::Interrupted { id });
                }
                let len = usize::from(pci & 0x0F);
                if len == 0 || len != f.data.len() - 1 {
                    return Err(FrameError::SingleLength {
                        id,
                        len,
                        have: f.data.len() - 1,
                    });
                }
                out.push(Message {
                    id,
                    data: f.data[1..=len].to_vec(),
                });
            }
            1 => {
                if open.contains_key(&id) {
                    return Err(FrameError::Interrupted { id });
                }
                let len =
                    (usize::from(pci & 0x0F) << 8) | usize::from(*f.data.get(1).unwrap_or(&0));
                if len < 8 || f.data.len() < 2 {
                    return Err(FrameError::FirstLength { id, len });
                }
                if f.data.len() != FRAME_BYTES {
                    return Err(FrameError::FrameSize {
                        id,
                        have: f.data.len(),
                    });
                }
                let data: Vec<u8> = f.data[2..].iter().copied().take(len).collect();
                open.insert(
                    id,
                    Partial {
                        want: len,
                        data,
                        next_seq: 1,
                    },
                );
            }
            2 => {
                let Some(p) = open.get_mut(&id) else {
                    return Err(FrameError::Orphan { id });
                };
                let seq = pci & 0x0F;
                if seq != p.next_seq {
                    return Err(FrameError::Sequence {
                        id,
                        want: p.next_seq,
                        got: seq,
                    });
                }
                p.next_seq = (p.next_seq + 1) & 0x0F;
                let room = p.want - p.data.len();
                if f.data.len() != FRAME_BYTES {
                    let have = f.data.len();
                    return Err(if have == room + 1 {
                        FrameError::Unpadded { id, have }
                    } else {
                        FrameError::FrameSize { id, have }
                    });
                }
                p.data.extend(f.data[1..].iter().copied().take(room));
                if p.data.len() == p.want
                    && let Some(done) = open.remove(&id)
                {
                    out.push(Message {
                        id,
                        data: done.data,
                    });
                }
            }
            _ => return Err(FrameError::FlowControl { id }),
        }
    }
    if let Some((&id, p)) = open.iter().next() {
        return Err(FrameError::Incomplete {
            id,
            want: p.want,
            have: p.data.len(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fr(id: u32, data: &[u8]) -> Frame {
        Frame {
            id,
            data: data.to_vec(),
        }
    }

    #[test]
    fn single_frames_drop_pci_and_are_their_stated_length() {
        let m = reassemble(&[fr(0x7E8, &[0x03, 0x7F, 0x22, 0x31])]).unwrap();
        assert_eq!(
            m,
            vec![Message {
                id: 0x7E8,
                data: vec![0x7F, 0x22, 0x31]
            }]
        );
        // A byte more than stated is a doubled byte as likely as padding; the adapter prints none.
        assert!(matches!(
            reassemble(&[fr(0x7E8, &[0x03, 0x7F, 0x22, 0x31, 0xAA])]),
            Err(FrameError::SingleLength { .. })
        ));
    }

    #[test]
    fn first_and_consecutive_frames_are_8_bytes_the_final_padded() {
        let ff = fr(0x7E8, &[0x10, 0x09, 1, 2, 3, 4, 5, 6]);
        assert_eq!(
            reassemble(&[ff.clone(), fr(0x7E8, &[0x21, 7, 8, 9, 0, 0, 0, 0])]).unwrap()[0].data,
            vec![1, 2, 3, 4, 5, 6, 7, 8, 9]
        );
        assert_eq!(
            reassemble(&[ff.clone(), fr(0x7E8, &[0x21, 7, 8, 9])]),
            Err(FrameError::Unpadded { id: 0x7E8, have: 4 })
        );
        assert_eq!(
            reassemble(&[ff.clone(), fr(0x7E8, &[0x21, 7, 8, 9, 0, 0])]),
            Err(FrameError::FrameSize { id: 0x7E8, have: 6 })
        );
        assert_eq!(
            reassemble(&[fr(0x7E8, &[0x10, 0x09, 1, 2, 3, 4, 5])]),
            Err(FrameError::FrameSize { id: 0x7E8, have: 7 })
        );
        let ff = fr(0x7E8, &[0x10, 0x10, 1, 2, 3, 4, 5, 6]);
        assert_eq!(
            reassemble(&[ff, fr(0x7E8, &[0x21, 7, 8, 9, 10, 11, 12])]),
            Err(FrameError::FrameSize { id: 0x7E8, have: 7 })
        );
    }

    #[test]
    fn the_manuals_vin_example_reassembles() {
        // FRPM rev F, ATH1 with ATCAF1: 7E8 10 14 49 02 01 31 47 31 / 21 ... / 22 ...
        let frames = [
            fr(0x7E8, &[0x10, 0x14, 0x49, 0x02, 0x01, 0x31, 0x47, 0x31]),
            fr(0x7E8, &[0x21, 0x4A, 0x43, 0x35, 0x34, 0x34, 0x34, 0x52]),
            fr(0x7E8, &[0x22, 0x37, 0x32, 0x35, 0x32, 0x33, 0x36, 0x37]),
        ];
        let m = reassemble(&frames).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(&m[0].data[..3], &[0x49, 0x02, 0x01]);
        assert_eq!(&m[0].data[3..], b"1G1JC5444R7252367");
    }

    #[test]
    fn interleaved_ids_reassemble_separately() {
        let frames = [
            fr(0x7E8, &[0x10, 0x09, 1, 2, 3, 4, 5, 6]),
            fr(0x7E9, &[0x02, 0x41, 0x00]),
            fr(0x7E8, &[0x21, 7, 8, 9, 0, 0, 0, 0]),
        ];
        let m = reassemble(&frames).unwrap();
        assert_eq!(
            m[0],
            Message {
                id: 0x7E9,
                data: vec![0x41, 0x00]
            }
        );
        assert_eq!(m[1].data, vec![1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn sequence_numbers_wrap_after_f() {
        let mut frames = vec![fr(0x72E, &[0x10, 0x6C, 0, 0, 0, 0, 0, 0])];
        let mut seq = 1u8;
        let mut have = 6usize;
        while have < 0x6C {
            frames.push(fr(0x72E, &[0x20 | seq, 1, 1, 1, 1, 1, 1, 1]));
            seq = (seq + 1) & 0x0F;
            have += 7;
        }
        assert_eq!(reassemble(&frames).unwrap()[0].data.len(), 0x6C);
    }

    #[test]
    fn broken_sequences_are_errors() {
        let ff = fr(0x7E8, &[0x10, 0x09, 1, 2, 3, 4, 5, 6]);
        assert_eq!(
            reassemble(&[ff.clone(), fr(0x7E8, &[0x22, 7, 8, 9])]),
            Err(FrameError::Sequence {
                id: 0x7E8,
                want: 1,
                got: 2
            })
        );
        assert_eq!(
            reassemble(std::slice::from_ref(&ff)),
            Err(FrameError::Incomplete {
                id: 0x7E8,
                want: 9,
                have: 6
            })
        );
        assert_eq!(
            reassemble(&[fr(0x7E8, &[0x21, 1])]),
            Err(FrameError::Orphan { id: 0x7E8 })
        );
        assert_eq!(
            reassemble(&[ff, fr(0x7E8, &[0x02, 0x41, 0x00])]),
            Err(FrameError::Interrupted { id: 0x7E8 })
        );
        assert!(matches!(
            reassemble(&[fr(0x7E8, &[0x05, 0x41])]),
            Err(FrameError::SingleLength { .. })
        ));
        assert!(matches!(
            reassemble(&[fr(0x7E8, &[0x10, 0x05, 1, 2, 3, 4, 5])]),
            Err(FrameError::FirstLength { .. })
        ));
        assert_eq!(
            reassemble(&[fr(0x7E8, &[0x30, 0, 0])]),
            Err(FrameError::FlowControl { id: 0x7E8 })
        );
        assert_eq!(
            reassemble(&[fr(0x7E8, &[])]),
            Err(FrameError::Empty { id: 0x7E8 })
        );
    }
}
