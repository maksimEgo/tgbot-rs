use std::{hint::black_box, time::Instant};
use tgbot_rs::{methods::SendMessage, types::Update};

fn measure(name: &str, mut f: impl FnMut()) {
    for _ in 0..1000 {
        f();
    }
    let mut samples = [0u128; 11];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..50_000 {
            f();
        }
        *sample = start.elapsed().as_nanos() / 50_000;
    }
    samples.sort_unstable();
    println!("{name}: median {} ns/op (11 batches of 50000)", samples[5]);
}

fn main() {
    println!(
        "Update {} B, Message {} B",
        size_of::<Update>(),
        size_of::<tgbot_rs::types::Message>()
    );
    let json = br#"{"update_id":1,"message":{"message_id":7,"date":123,"chat":{"id":42,"type":"private"},"text":"hello"}}"#;
    let mut req = SendMessage::new("hello".into());
    req.chat_id = Some(42.into());
    println!("UpdateRef {} B", size_of::<tgbot_rs::UpdateRef>());
    measure("compact UpdateRef", || {
        black_box(tgbot_rs::UpdateRef::parse(black_box(json)).unwrap());
    });
    measure("compact + MessageRef", || {
        let update = tgbot_rs::UpdateRef::parse(black_box(json)).unwrap();
        black_box(update.payload::<tgbot_rs::MessageRef>().unwrap());
    });
    measure("borrow UpdateView", || {
        black_box(serde_json::from_slice::<tgbot_rs::UpdateView>(black_box(json)).unwrap());
    });
    measure("decode Update", || {
        black_box(serde_json::from_slice::<Update>(black_box(json)).unwrap());
    });
    measure("encode sendMessage", || {
        black_box(serde_json::to_vec(black_box(&req)).unwrap());
    });

    let test=br#"{"update_id":15,"message":{"message_id":18,"date":1711111111,"chat":{"id":42,"type":"private","first_name":"Alice"},"from":{"id":42,"is_bot":false,"first_name":"Alice"},"text":"hello"}}"#;
    measure("185B routed message", || {
        black_box(tgbot_rs::RoutedUpdate::parse(black_box(test)).unwrap());
    });
    measure("185B compact + message", || {
        let event = tgbot_rs::UpdateRef::parse(black_box(test)).unwrap();
        black_box(event.payload::<tgbot_rs::MessageRef>().unwrap());
    });
    measure("185B owned", || {
        black_box(serde_json::from_slice::<Update>(black_box(test)).unwrap());
    });
    measure("185B single-pass message", || {
        black_box(serde_json::from_slice::<tgbot_rs::MessageUpdateRef>(black_box(test)).unwrap());
    });
    #[cfg(feature = "simd")]
    {
        let mut decoder = tgbot_rs::simd::SimdDecoder::new(test.len());
        let mut buf = test.to_vec();
        measure("185B SIMD owned + copy", || {
            buf.copy_from_slice(black_box(test));
            black_box(decoder.decode(&mut buf).unwrap());
        });
    }
}
