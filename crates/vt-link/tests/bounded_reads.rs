//! Every read of the adapter holds a bounded amount of what comes, whatever the rate or the
//! time: measured by effect, as the heap's peak while megabytes stream in. One test, so nothing
//! else allocates in this binary while it measures.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;
use vt_link::elm::{BYTES_KEPT, LinkError, Timeouts};
use vt_link::{Approved, Link, Reset, Transport};

struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed straight to the system allocator; the counters only observe.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        LIVE.fetch_sub(layout.size(), Relaxed);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// What `f` reports streaming, and the most the heap grew above its level at the start while
/// it ran.
fn peak_growth(f: impl FnOnce() -> usize) -> (usize, usize) {
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let streamed = f();
    (streamed, PEAK.load(Relaxed) - base)
}

const FRAME: &[u8] = b"7E803410D66\r";

/// How the adapter answers one line: `bytes` of `pattern` over and over, then `end`, a read
/// every `pace`.
#[derive(Clone, Copy)]
struct Answer {
    line: &'static str,
    pattern: &'static [u8],
    bytes: usize,
    end: Option<&'static [u8]>,
    pace: Option<Duration>,
}

/// An adapter that streams each line's answer as it is read, from a pattern, so the stream
/// itself holds nothing. A line not listed answers OK.
struct Stream {
    answers: Vec<Answer>,
    now: Option<Answer>,
    sent: usize,
    /// Every byte read, across answers.
    total: usize,
}

impl Stream {
    fn new(answers: Vec<Answer>) -> Stream {
        Stream {
            answers,
            now: None,
            sent: 0,
            total: 0,
        }
    }
}

impl Transport for Stream {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        self.now = Some(
            self.answers
                .iter()
                .find(|a| a.line == line.text())
                .copied()
                .unwrap_or(Answer {
                    line: "",
                    pattern: b"",
                    bytes: 0,
                    end: Some(b"OK\r\r>"),
                    pace: None,
                }),
        );
        self.sent = 0;
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let Some(a) = self.now.as_mut() else {
            std::thread::sleep(timeout);
            return Ok(0);
        };
        if let Some(pace) = a.pace {
            std::thread::sleep(pace);
        }
        if self.sent < a.bytes {
            let n = buf.len().min(a.bytes - self.sent);
            for (i, b) in buf[..n].iter_mut().enumerate() {
                *b = a.pattern[(self.sent + i) % a.pattern.len()];
            }
            self.sent += n;
            self.total += n;
            return Ok(n);
        }
        if let Some(end) = a.end.take() {
            buf[..end.len()].copy_from_slice(end);
            self.total += end.len();
            return Ok(end.len());
        }
        std::thread::sleep(timeout);
        Ok(0)
    }

    fn describe(&self) -> String {
        "stream".into()
    }
}

/// The start of a result, which may hold megabytes.
fn short(r: &Result<Option<String>, LinkError>) -> String {
    format!("{r:?}").chars().take(160).collect()
}

fn link(answers: Vec<Answer>) -> Link<Stream> {
    let mut l = Link::new(Stream::new(answers));
    l.timeouts = Timeouts {
        command: Duration::from_millis(200),
        reset: Duration::from_millis(200),
        request: Duration::from_millis(100),
        quiet: Duration::from_millis(30),
    };
    l
}

#[test]
fn every_read_holds_a_bounded_amount_however_much_comes() {
    // Room for what is kept, a read's chunk, the log and allocator rounding; far below a stream.
    let bound = 16 * BYTES_KEPT;
    let mb = 1 << 20;
    let mut peaks = Vec::new();
    let streamed = |l: &Link<Stream>| l.transport().total;

    let answer = Answer {
        line: "ATI",
        pattern: FRAME,
        bytes: 4 * mb,
        end: Some(b"\r>"),
        pace: None,
    };
    peaks.push((
        "an answer past the limit with its prompt",
        peak_growth(|| {
            let mut l = link(vec![answer]);
            // TooLong is decided at the prompt, so the whole stream has to arrive before the
            // deadline: a 200 ms one turned this into a Timeout on a slow runner. The prompt
            // case gets a deadline no stream reaches; the timeout cases keep the short one.
            l.timeouts.command = Duration::from_secs(30);
            let r = l.query("ATI");
            assert!(matches!(r, Err(LinkError::TooLong { .. })), "{}", short(&r));
            streamed(&l)
        }),
    ));
    peaks.push((
        "an answer with no prompt",
        peak_growth(|| {
            let mut l = link(vec![Answer {
                end: None,
                ..answer
            }]);
            let r = l.query("ATI");
            assert!(matches!(r, Err(LinkError::Timeout { .. })), "{}", short(&r));
            streamed(&l)
        }),
    ));

    let listen = Answer {
        line: "STMA",
        pattern: FRAME,
        bytes: (2 * mb / FRAME.len()) * FRAME.len(),
        end: Some(b"BUFFER FULL\r\r>"),
        pace: None,
    };
    peaks.push((
        "a listen of frames",
        peak_growth(|| {
            let mut l = link(vec![listen]);
            let r = l.listen(Duration::from_secs(30)).unwrap();
            assert_eq!(r.frames, listen.bytes / FRAME.len());
            streamed(&l)
        }),
    ));
    peaks.push((
        "a listen of one line with no end",
        peak_growth(|| {
            let mut l = link(vec![Answer {
                pattern: b"7",
                ..listen
            }]);
            let r = l.listen(Duration::from_secs(30)).unwrap();
            assert_eq!((r.frames, r.errors), (0, 0));
            streamed(&l)
        }),
    ));

    peaks.push((
        "a timeout then the drain on a line that never goes quiet",
        peak_growth(|| {
            let mut l = link(vec![Answer {
                line: "STI",
                pattern: FRAME,
                bytes: usize::MAX,
                end: None,
                pace: Some(Duration::from_millis(1)),
            }]);
            let r = l.query("STI");
            assert!(matches!(r, Err(LinkError::Timeout { .. })), "{}", short(&r));
            let r = l.init(Reset::Full).map(|_| None);
            assert!(
                matches!(r, Err(LinkError::NeverQuiet { .. })),
                "{}",
                short(&r)
            );
            streamed(&l)
        }),
    ));

    for (case, (streamed, peak)) in &peaks {
        eprintln!("{case}: {streamed} bytes streamed, the heap grew {peak} bytes at most");
    }
    for (case, (_, peak)) in &peaks {
        assert!(
            *peak < bound,
            "{case}: the heap grew {peak} bytes, over {bound}"
        );
    }
}
