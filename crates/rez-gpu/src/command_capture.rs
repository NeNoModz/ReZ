//! Opt-in recording of CPU planning inputs and observed answers. No raw
//! addresses or resource contents leave the process. Never call the GPU
//! under the recorder lock.
use crate::barriers::Global;
use std::{
    collections::HashMap,
    fmt::Write,
    fs::File,
    io::Write as _,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

struct Trace {
    file: File,
    ids: HashMap<(char, usize), u64>,
    count: usize,
    target: usize,
    text: String,
}
impl Trace {
    fn token(&mut self, kind: char, address: usize) -> u64 {
        let next = self.ids.len() as u64 + 1;
        *self.ids.entry((kind, address)).or_insert(next)
    }
    fn open() -> Option<Mutex<Self>> {
        let path = std::env::var_os("REZ_COMMAND_TRACE")?;
        let file = File::create_new(&path)
            .map_err(|e| eprintln!("REZ command trace: {e}"))
            .ok()?;
        let target = std::env::var("REZ_COMMAND_EVENTS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(32768usize)
            .clamp(1, 100000);
        Some(Mutex::new(Self {
            file,
            ids: HashMap::new(),
            count: 0,
            target,
            text: "REZCPU1\n".into(),
        }))
    }
}

static TRACE: OnceLock<Option<Mutex<Trace>>> = OnceLock::new();
static DONE: AtomicBool = AtomicBool::new(false);
pub(crate) fn enabled() -> bool {
    !DONE.load(Ordering::Relaxed) && TRACE.get_or_init(Trace::open).is_some()
}

fn record(submit: bool, append: impl FnOnce(&mut Trace)) {
    if !enabled() {
        return;
    }
    let Some(Some(lock)) = TRACE.get() else {
        return;
    };
    let Ok(mut t) = lock.lock() else { return };
    if DONE.load(Ordering::Relaxed) {
        return;
    }
    append(&mut t);
    t.text.push('\n');
    t.count += 1;
    if (submit && t.count >= t.target) || t.count >= 131072 || t.text.len() >= 16 * 1024 * 1024 {
        DONE.store(true, Ordering::Relaxed);
        let count = t.count;
        let _ = writeln!(t.text, "END {count}");
        let text = std::mem::take(&mut t.text);
        t.ids = HashMap::new();
        if let Err(e) = t.file.write_all(text.as_bytes()) {
            eprintln!("REZ command trace: {e}");
        }
    }
}
fn words(text: &mut String, values: &[u32]) {
    for value in values {
        let _ = write!(text, " {value}");
    }
}
pub(crate) fn draw(id: u64, args: &[u32]) {
    record(false, |t| {
        let _ = write!(t.text, "{} {id}", if args.len() == 4 { 'D' } else { 'I' });
        words(&mut t.text, args);
    })
}
pub(crate) fn dispatch(id: u64, threads: bool, asked: [u32; 3], group: [u32; 3], result: [u32; 3]) {
    record(false, |t| {
        let _ = write!(t.text, "C {id} {}", u8::from(threads));
        for a in [asked, group, result] {
            words(&mut t.text, &a);
        }
    })
}
pub(crate) fn barriers(id: u64, on: bool, before: &[Global], after: &[Global]) {
    record(false, |t| {
        let _ = write!(
            t.text,
            "B {id} {} {} {}",
            u8::from(on),
            before.len(),
            after.len()
        );
        for g in before.iter().chain(after) {
            words(&mut t.text, &g.sync);
            words(&mut t.text, &g.access);
        }
    })
}
pub(crate) fn transition(id: u64, resource: usize, sub: [u32; 6], layout: u32, written: bool) {
    record(false, |t| {
        let key = t.token('R', resource);
        let _ = write!(t.text, "T {id} {key}");
        words(&mut t.text, &sub);
        let _ = write!(t.text, " {layout} {}", u8::from(written));
    })
}
pub(crate) fn lookup(
    id: u64,
    resource: usize,
    shape: [u32; 3],
    initial: u32,
    index: u32,
    result: Option<u32>,
) {
    record(false, |t| {
        let key = t.token('R', resource);
        let _ = write!(t.text, "L {id} {key}");
        words(&mut t.text, &shape);
        let _ = write!(
            t.text,
            " {initial} {index} {}",
            result.map_or(u64::MAX, u64::from)
        );
    })
}
pub(crate) fn execute(queue: usize, ids: &[u64]) {
    record(true, |t| {
        let q = t.token('Q', queue);
        let _ = write!(t.text, "E {q} {}", ids.len());
        for id in ids {
            let _ = write!(t.text, " {id}");
        }
    })
}
pub(crate) fn fence(op: char, queue: usize, fence: usize, value: u64) {
    record(false, |t| {
        let q = t.token('Q', queue);
        let f = t.token('F', fence);
        let _ = write!(t.text, "{op} {q} {f} {value}");
    })
}
