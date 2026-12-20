//! Count allocations independently of the timing benchmarks.
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};
use tgbot_rs::{MessageRef, UpdateRef, types::Update};
#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn measure<T>(label: &str, mut f: impl FnMut() -> T) {
    black_box(f());
    let region = Region::new(GLOBAL);
    for _ in 0..1000 {
        black_box(f());
    }
    let s = region.change();
    println!(
        "{label}: {} allocations, {} reallocations, {} B per operation",
        s.allocations / 1000,
        s.reallocations / 1000,
        s.bytes_allocated / 1000
    );
}

mod support;
fn main() {
    let page = support::page(0);
    let mut buffer = tgbot_rs::KeyBuffer::default();
    println!(
        "EventKey {} B, RoutedUpdate {} B",
        size_of::<tgbot_rs::EventKey>(),
        size_of::<tgbot_rs::RoutedUpdate>()
    );
    let region = Region::new(GLOBAL);
    assert_eq!(buffer.decode(&page).unwrap().len(), 100);
    let initial = region.change();
    println!(
        "first page of 100 keys: {} allocations, {} B",
        initial.allocations, initial.bytes_allocated
    );
    let repeated = Region::new(GLOBAL);
    for _ in 0..1000 {
        black_box(buffer.decode(black_box(&page)).unwrap());
    }
    let reused = repeated.change();
    println!(
        "1000 repeated pages of 100 keys: {} allocations, {} reallocations, {} B total",
        reused.allocations, reused.reallocations, reused.bytes_allocated
    );
    assert_eq!((reused.allocations, reused.reallocations), (0, 0));
    #[derive(serde::Deserialize)]
    struct Page<'a> {
        #[serde(borrow)]
        result: Vec<tgbot_rs::RoutedUpdate<'a>>,
    }
    measure("routed (100 events per operation)", || {
        let result: Page = serde_json::from_slice(&page).unwrap();
        black_box(result.result);
    });
    let json=br#"{"update_id":15,"message":{"message_id":18,"date":1711111111,"chat":{"id":42,"type":"private","first_name":"Alice"},"from":{"id":42,"is_bot":false,"first_name":"Alice"},"text":"hello"}}"#;
    measure("routed message", || {
        tgbot_rs::RoutedUpdate::parse(black_box(json)).unwrap()
    });
    measure("owned", || {
        serde_json::from_slice::<Update>(black_box(json)).unwrap()
    });
    measure("compact", || UpdateRef::parse(black_box(json)).unwrap());
    measure("compact + message", || {
        UpdateRef::parse(black_box(json))
            .unwrap()
            .payload::<MessageRef>()
            .unwrap()
    });

    measure("single-pass message", || {
        serde_json::from_slice::<tgbot_rs::MessageUpdateRef>(black_box(json)).unwrap()
    });
    #[cfg(feature = "simd")]
    {
        let mut decoder = tgbot_rs::simd::SimdDecoder::new(json.len());
        let mut buf = json.to_vec();
        measure("SIMD owned + copy", || {
            buf.copy_from_slice(black_box(json));
            decoder.decode(&mut buf).unwrap()
        });
    }
}
