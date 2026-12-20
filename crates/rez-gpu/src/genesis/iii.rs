//! Genesis III. Switches are sampled once and cannot change mid-recording.
use std::sync::OnceLock;

pub(crate) const DESCRIPTORS: u16 = 1;
pub(crate) const DECODE: u16 = 2;
pub(crate) const SYNC: u16 = 4;
pub(crate) const BATCH: u16 = 8;
pub(crate) const PARALLEL: u16 = 16;
pub(crate) const MEMORY: u16 = 32;
pub(crate) const CACHE: u16 = 64;
pub(crate) const LAYOUT: u16 = 128;
pub(crate) const BARRIERS: u16 = 256;
const NAMES: [&str; 9] = [
    "descriptors",
    "decode",
    "sync",
    "batch",
    "parallel",
    "memory",
    "cache",
    "layout",
    "barriers",
];

fn mask(disabled: &str) -> u16 {
    let mut selected = (1 << NAMES.len()) - 1;
    for word in disabled.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        // An unknown switch fails closed, including "all".
        let Some(i) = NAMES.iter().position(|s| s.eq_ignore_ascii_case(word)) else {
            return 0;
        };
        selected &= !(1 << i);
    }
    selected
}
#[inline]
pub(crate) fn enabled(bit: u16) -> bool {
    static MASK: OnceLock<u16> = OnceLock::new();
    cfg!(feature = "genesis-iii")
        && (*MASK.get_or_init(|| {
            let value = mask(&std::env::var("REZ_G3_DISABLE").unwrap_or_default());
            eprintln!("ReZ Genesis III experimental CPU mask {value:#05x}");
            value
        }) & bit
            != 0)
}

// Preserve the original floor division for handles inside a descriptor.
pub(crate) fn index(offset: u64, step: u32, count: u32) -> Option<u32> {
    let n = if step.is_power_of_two() {
        offset >> step.trailing_zeros()
    } else {
        offset.checked_div(u64::from(step))?
    };
    (n < u64::from(count)).then_some(n as u32)
}

// A hit needs neither a fence query nor a write to the shared watermark.
// The caller serializes publication with the destination queue's wait lock.
#[inline]
pub(crate) fn completed(
    known: u64,
    wanted: u64,
    read: impl FnOnce() -> u64,
    publish: impl FnOnce(u64),
) -> bool {
    if known >= wanted {
        return true;
    }
    let value = read();
    // Only publish a completed dependency. D3D12 reports MAX on removal.
    if value >= wanted && value != u64::MAX {
        publish(value);
    }
    value >= wanted
}

// Keep block sizes aligned with the pool tiers. Only reduce the normal size
// when slack is scarce. This never increases the placement budget.
pub(crate) fn block(normal: u64, headroom: u64) -> u64 {
    let cap = if headroom < 2 << 30 {
        32 << 20
    } else if headroom < 6 << 30 {
        64 << 20
    } else {
        normal
    };
    normal.min(cap)
}

#[inline]
pub(crate) fn words(stream: &[u64]) -> impl Iterator<Item = (u64, &[u64])> {
    let mut rest = stream;
    std::iter::from_fn(move || {
        let (&header, body) = rest.split_first()?;
        let (args, next) = body
            .split_at_checked((header >> 16) as usize)
            .unwrap_or((body, &[]));
        rest = next;
        Some((header & 0xffff, args))
    })
}

// Reconstruct a short group array on the stack. The consumer must finish
// using the group pointers before the backing storage goes out of scope.
#[inline]
pub(crate) fn with_groups<T: Copy, R>(
    n: usize,
    empty: T,
    mut build: impl FnMut(usize) -> T,
    consume: impl FnOnce(&[T]) -> R,
) -> R {
    const INLINE: usize = 4;
    if n <= INLINE {
        let mut groups = [empty; INLINE];
        for (i, slot) in groups[..n].iter_mut().enumerate() {
            *slot = build(i);
        }
        consume(&groups[..n])
    } else {
        let groups: Vec<_> = (0..n).map(build).collect();
        consume(&groups)
    }
}

// If every pending job is already in position, claiming the first is
// sufficient. The remaining jobs need no movement or temporary storage.
pub(crate) fn in_order<T>(
    queue: &std::collections::VecDeque<T>,
    pending: &[T],
    same: impl Fn(&T, &T) -> bool,
    done: impl Fn(&T) -> bool,
) -> bool {
    !pending.is_empty()
        && pending.len() <= queue.len()
        && queue
            .iter()
            .zip(pending)
            .all(|(a, b)| same(a, b) && !done(b))
}

// Indexing loses to small scans. Keep the original scan when most of
// the first eight jobs match, including a nearly FIFO queue.
pub(crate) fn index_queue<T>(
    queue: &std::collections::VecDeque<T>,
    pending: &[T],
    same: impl Fn(&T, &T) -> bool,
) -> bool {
    queue.len() >= 256
        && pending.len() >= 256
        && queue.len() <= pending.len().saturating_mul(4)
        && pending.len() <= queue.len().saturating_mul(4)
        && queue
            .iter()
            .zip(pending)
            .take(8)
            .filter(|(a, b)| same(a, b))
            .count()
            < 4
}

// Use one bucket per pending recording (rounded up). Each bucket chains
// pending indices in stable priority order. The high bits of the product
// spread aligned Arc pointers. A bucket match alone never claims a job.
pub(crate) fn promote<T>(
    queue: &mut std::collections::VecDeque<T>,
    pending: &[T],
    key: impl Fn(&T) -> usize,
    done: impl Fn(&T) -> bool,
) -> (Option<T>, usize) {
    let buckets = pending.len().max(2).next_power_of_two();
    let shift = u64::BITS - buckets.trailing_zeros();
    let bucket = |k: usize| ((k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> shift) as usize;
    const END: usize = usize::MAX;
    let mut heads = vec![END; buckets];
    let mut slots: Vec<(usize, Option<T>)> = (0..pending.len()).map(|_| (END, None)).collect();
    for (i, r) in pending.iter().enumerate().rev() {
        if !done(r) {
            slots[i].0 = std::mem::replace(&mut heads[bucket(key(r))], i);
        }
    }
    // Rotate unmatched jobs to the back once, in their original order.
    'queue: for _ in 0..queue.len() {
        let item = queue.pop_front().unwrap();
        let k = key(&item);
        let mut i = heads[bucket(k)];
        while i != END {
            let (next, slot) = &mut slots[i];
            if slot.is_none() && key(&pending[i]) == k {
                *slot = Some(item);
                continue 'queue;
            }
            i = *next;
        }
        queue.push_back(item);
    }
    // Reinsert directly from ranked slots, without a second output vector.
    let start = queue.len();
    let mut ordered = slots.into_iter().filter_map(|(_, item)| item);
    let first = ordered.next();
    for item in ordered.rev() {
        queue.push_front(item);
    }
    (first, queue.len() - start)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switches() {
        assert_eq!(mask(""), 511);
        assert_eq!(mask("MEMORY, layout,layout"), 511 & !(MEMORY | LAYOUT));
        assert_eq!(mask("all"), 0);
        assert_eq!(mask("typo"), 0);
    }
    #[test]
    fn descriptors() {
        for step in [16u32, 32, 128, 24] {
            for n in [0, 1, 1023, u32::MAX] {
                let end = u64::from(n) * u64::from(step);
                for off in [
                    0,
                    1,
                    15,
                    16,
                    31,
                    32,
                    127,
                    128,
                    end.saturating_sub(1),
                    end,
                    u64::MAX,
                ] {
                    let i = off / u64::from(step);
                    assert_eq!(index(off, step, n), (i < u64::from(n)).then_some(i as u32));
                }
            }
        }
    }
    #[test]
    fn fence_progress() {
        let mut seen = 0;
        assert!(completed(seen, 2, || 5, |v| seen = v));
        assert_eq!(seen, 5);
        for wanted in [4, 5] {
            assert!(completed(
                seen,
                wanted,
                || panic!("read on hit"),
                |_| panic!("store on hit")
            ));
        }
        assert!(!completed(seen, 7, || 6, |_| panic!("incomplete")));
        assert!(completed(
            seen,
            8,
            || u64::MAX,
            |_| panic!("device removed")
        ));
        assert!(completed(seen, 6, || 6, |v| seen = v));
        assert_eq!(seen, 6);
    }
    #[test]
    fn tiers() {
        assert_eq!(block(128 << 20, 5 << 30), 64 << 20);
        assert_eq!(block(128 << 20, 6 << 30), 128 << 20);
        assert_eq!(block(32 << 20, 12 << 30), 32 << 20);
    }
    #[test]
    fn decode_all_prefixes() {
        let input = [
            3 << 16 | 1,
            u64::MAX,
            3,
            2,
            0,
            1 << 16 | 45,
            11,
            u64::MAX,
            4,
        ];
        for end in 0..=input.len() {
            let mut stream = &input[..end];
            let mut expected = vec![];
            while let Some((&h, body)) = stream.split_first() {
                let n = ((h >> 16) as usize).min(body.len());
                expected.push((h & 0xffff, &body[..n]));
                stream = &body[n..];
            }
            assert_eq!(words(&input[..end]).collect::<Vec<_>>(), expected);
        }
    }
    #[test]
    fn group_storage_preserves_order_and_length() {
        for n in 0..=256 {
            let mut built = 0;
            let got = with_groups(
                n,
                0,
                |i| {
                    assert_eq!(built, i);
                    built += 1;
                    i + 1
                },
                |groups| groups.to_vec(),
            );
            assert_eq!(got, (1..=n).collect::<Vec<_>>());
            assert_eq!(built, n);
        }
    }

    #[test]
    fn queue_cutover() {
        let mut pending = (0..512).collect::<Vec<usize>>();
        let queue = pending.iter().copied().collect();
        assert!(in_order(&queue, &pending[..256], usize::eq, |_| false));
        assert!(!in_order(&queue, &pending, usize::eq, |v| *v == 12));
        assert!(!in_order(&queue, &[], usize::eq, |_| false));
        assert!(!index_queue(&queue, &pending, usize::eq));
        pending.swap(0, 1);
        assert!(!in_order(&queue, &pending, usize::eq, |_| false));
        assert!(!index_queue(&queue, &pending, usize::eq));
        pending.reverse();
        assert!(!index_queue(&queue, &pending[..255], usize::eq));
        assert!(index_queue(&queue, &pending, usize::eq));
    }

    #[test]
    fn promotions() {
        use std::collections::VecDeque;
        for n in (0..96).chain([255, 256, 257, 511, 512, 1024]) {
            // Wrapped queue, repeating keys and holes. Distinct serials
            // make any reordering of duplicate or unrelated jobs visible.
            let mut a: VecDeque<_> = (0..n).map(|i| ((i * 13 % (n / 2 + 1)) << 6, i)).collect();
            let mut b = a.clone();
            a.rotate_left(n / 3);
            b.rotate_left(n / 3);
            let pending = (0..n * 2)
                .map(|i| (((i * 17 + 5) % (n + 2)) << 6, i))
                .collect::<Vec<_>>();
            let mut expected = Vec::new();
            for &(k, serial) in &pending {
                if serial % 7 != 0
                    && let Some(i) = a.iter().position(|x| x.0 == k)
                {
                    expected.push(a.remove(i).unwrap());
                }
            }
            let mut ordered = expected.into_iter();
            let first = ordered.next();
            let remaining = ordered.len();
            for item in ordered.rev() {
                a.push_front(item);
            }
            let result = promote(&mut b, &pending, |x| x.0, |x| x.1 % 7 == 0);
            assert_eq!(result, (first, remaining));
            assert_eq!(a, b);
        }
    }
}
