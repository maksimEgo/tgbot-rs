//! Standalone comparison so parser dependencies never enter the library.
use frankenstein::updates::{Update as Frankenstein, UpdateContent};
use std::hint::black_box;
use teloxide_core::types::{Update as Teloxide, UpdateKind};
use tgbot_rs::types::Update;

#[cfg(feature = "allocations")]
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

fn run<T>(label: &str, mut f: impl FnMut() -> T) {
    for _ in 0..1000 {
        black_box(f());
    }
    #[cfg(feature = "allocations")]
    {
        let region = stats_alloc::Region::new(GLOBAL);
        for _ in 0..1000 {
            black_box(f());
        }
        let stats = region.change();
        println!(
            "{label}: {} allocations + {} reallocations, {} B",
            stats.allocations / 1000,
            stats.reallocations / 1000,
            stats.bytes_allocated / 1000
        );
    }
    #[cfg(not(feature = "allocations"))]
    {
        let mut samples = [0; 11];
        for item in &mut samples {
            let now = std::time::Instant::now();
            for _ in 0..20000 {
                black_box(f());
            }
            *item = now.elapsed().as_nanos() / 20000;
        }
        samples.sort_unstable();
        println!("{label}: {} ns", samples[5]);
    }
}

fn main() {
    for (name, body) in [
        ("text", r#""text":"hello""#),
        (
            "photo",
            r#""photo":[{"file_id":"a","file_unique_id":"b","width":90,"height":60,"file_size":120},{"file_id":"c","file_unique_id":"d","width":800,"height":600,"file_size":32768}],"caption":"hello""#,
        ),
    ] {
        let text = format!(
            r#"{{"update_id":15,"message":{{"message_id":18,"date":1711111111,"chat":{{"id":42,"type":"private","first_name":"Alice"}},"from":{{"id":42,"is_bot":false,"first_name":"Alice"}},{body}}}}}"#
        );
        let data = text.as_bytes();
        println!("{name} {} bytes", data.len());
        let UpdateKind::Message(t) = serde_json::from_slice::<Teloxide>(data).unwrap().kind else {
            panic!("teloxide fallback")
        };
        let UpdateContent::Message(f) = serde_json::from_slice::<Frankenstein>(data)
            .unwrap()
            .content
        else {
            panic!("frankenstein fallback")
        };
        let ours = serde_json::from_slice::<Update>(data)
            .unwrap()
            .message
            .unwrap();
        assert_eq!(ours.text, f.text);
        assert_eq!(ours.text.as_deref(), t.text());
        let count = if name == "photo" { Some(2) } else { None };
        assert_eq!(ours.photo.as_ref().map(Vec::len), count);
        assert_eq!(f.photo.as_ref().map(Vec::len), count);
        assert_eq!(t.photo().map(|p| p.len()), count);
        run("tgbot-rs", || {
            serde_json::from_slice::<Update>(black_box(data)).unwrap()
        });
        run("frankenstein", || {
            serde_json::from_slice::<Frankenstein>(black_box(data)).unwrap()
        });
        run("teloxide-core", || {
            serde_json::from_slice::<Teloxide>(black_box(data)).unwrap()
        });
        run("tgbot-rs sonic", || {
            sonic_rs::from_slice::<Update>(black_box(data)).unwrap()
        });
        run("tgbot-rs simd incl mutable copy", || {
            simd_json::serde::from_slice::<Update>(&mut black_box(data).to_vec()).unwrap()
        });
        run("borrowed envelope only", || {
            serde_json::from_slice::<tgbot_rs::UpdateView>(black_box(data)).unwrap()
        });
    }
}
