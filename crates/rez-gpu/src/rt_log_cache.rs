//! Thread-local confirmation of monotonically retained warning registries.
//! The original global registry and warning callback remain authoritative.
use std::{cell::RefCell,collections::HashSet,sync::Mutex};
thread_local! { static SEEN:RefCell<[(usize,HashSet<String>);2]>=RefCell::new([(0,HashSet::new()),(0,HashSet::new())]); }
pub(super) fn warn_once(kind:usize,hash:&str,shared:&'static Mutex<Vec<String>>,emit:impl FnOnce()) {
    with_cache(kind,hash,shared,crate::cpu_experiment::rt_log_cache(),emit)
}
fn with_cache(kind:usize,hash:&str,shared:&'static Mutex<Vec<String>>,enabled:bool,emit:impl FnOnce()) {
    let registry=std::ptr::from_ref(shared) as usize;
    if enabled && SEEN.try_with(|s|s.try_borrow().is_ok_and(|s|s[kind].0==registry && s[kind].1.contains(hash))).unwrap_or(false) {return;}
    {
        let mut said=shared.lock().unwrap_or_else(|e|e.into_inner());
        if !said.iter().any(|h|h==hash) {said.push(hash.to_owned());emit();}
    }
    if enabled {let _=SEEN.try_with(|s| {if let Ok(mut s)=s.try_borrow_mut() {if s[kind].0!=registry {s[kind].0=registry;s[kind].1.clear();} if s[kind].1.len()<256 {s[kind].1.insert(hash.to_owned());}}});}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rt_log_cache_preserves_global_once_across_threads_and_cache_capacity() {
        static SAID:Mutex<Vec<String>>=Mutex::new(Vec::new());
        static WARNINGS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..4 {scope.spawn(|| {
                for _ in 0..3 {for i in 0..300 {
                    with_cache(0,&format!("unit-rt-cache-{i}"),&SAID,true,|| {WARNINGS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);});
                }}
            });}
        });
        assert_eq!(WARNINGS.load(std::sync::atomic::Ordering::Relaxed),300);
        assert_eq!(SAID.lock().unwrap().len(),300);
        with_cache(0,"unit-rt-cache-0",&SAID,false,||panic!("old registry still authoritative"));
    }
}
