use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use potoo_gportugol_interpreter::{InputPrompt, RuntimeIo, execute};

struct CountingAllocator;
static TRACK: AtomicBool = AtomicBool::new(false);
static BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if TRACK.load(Ordering::Relaxed) {
            BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[derive(Default)]
struct Host(String);

impl RuntimeIo for Host {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }

    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".into())
    }
}

#[test]
fn repeated_numeric_calls_do_not_allocate_argument_vectors() {
    let source = "algoritmo teste; variáveis i: inteiro; x: real; fim-variáveis início i := 0; enquanto i < 5000 faça x := absoluto(-3.5); i := i + 1; fim-enquanto imprima(x); fim";
    let mut host = Host::default();
    TRACK.store(true, Ordering::Relaxed);
    let result = execute(source, &mut host);
    TRACK.store(false, Ordering::Relaxed);
    let allocated = BYTES.load(Ordering::Relaxed);
    result.unwrap();
    assert_eq!(host.0, "3.50\n");
    assert!(
        allocated < 300_000,
        "numeric calls allocated {allocated} bytes"
    );
}
