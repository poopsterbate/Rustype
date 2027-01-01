//! A serial queue for SQLite, bundle validation and library teardown.
use crate::cocoa::*;
use std::sync::OnceLock;
type Queue = *mut c_void;
unsafe extern "C" {
    static _dispatch_main_q: u8;
    fn dispatch_queue_create(label: *const c_char, attr: Queue) -> Queue;
    fn dispatch_after_f(when: u64, q: Queue, context: Queue, f: extern "C" fn(Queue));
    fn dispatch_time(when: u64, nanos: i64) -> u64;
}
pub fn worker() -> Queue {
    static Q: OnceLock<usize> = OnceLock::new();
    *Q.get_or_init(|| unsafe {
        dispatch_queue_create(
            c"io.github.poopsterbate.Rustype.engine".as_ptr(),
            null_mut(),
        ) as usize
    }) as Queue
}
fn enqueue<F: FnOnce() + Send + 'static>(queue: Queue, delay: i64, job: F) {
    extern "C" fn run<F: FnOnce()>(p: Queue) {
        let job = unsafe { Box::from_raw(p.cast::<F>()) };
        autoreleasepool(|_| job());
    }
    unsafe {
        dispatch_after_f(
            dispatch_time(0, delay * 1_000_000),
            queue,
            Box::into_raw(Box::new(job)).cast(),
            run::<F>,
        )
    }
}
pub fn background(delay: i64, job: impl FnOnce() + Send + 'static) {
    enqueue(worker(), delay, job)
}
pub fn main_thread(job: impl FnOnce() + Send + 'static) {
    enqueue((&raw const _dispatch_main_q).cast_mut().cast(), 0, job)
}
