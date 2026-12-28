use std::sync::{Mutex, MutexGuard};

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::lock;
    use std::sync::{Arc, Mutex};

    #[test]
    fn lock_recovers_after_a_poisoned_worker() {
        let shared = Arc::new(Mutex::new(vec![1, 2]));
        let worker = Arc::clone(&shared);
        let _ = std::thread::spawn(move || {
            let _guard = worker.lock().unwrap();
            panic!("worker failed");
        })
        .join();
        lock(&shared).push(3);
        assert_eq!(*lock(&shared), vec![1, 2, 3]);
    }
}
