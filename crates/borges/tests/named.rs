use borges::{domain::Bus, error::DispatchError, interface::*, model::*};

#[derive(Request)]
struct Cast(u8);

type Log = Vec<String>;

fn encode(cast: &Cast) -> Result<Vec<u8>, String> {
    Ok(vec![cast.0])
}

fn decode(bytes: &[u8]) -> Result<Cast, String> {
    bytes.first().map(|cost| Cast(*cost)).ok_or("empty".into())
}

#[test]
fn types_rust_has_never_seen_can_be_validated_and_resolved() {
    let mut bus = Bus::<Log>::new();
    let mut log = Log::new();
    bus.validate_named("Jump", Priority(0), |_, bytes, _| bytes[0] < 5);
    bus.resolve_named("Jump", |_, bytes, log: &mut Log, _| {
        log.push(format!("jumped {}", bytes[0]));
    })
    .unwrap();
    bus.react_named("Rejected<Jump>", Priority(0), |no, bytes, _, out| {
        assert!(no.rejection().is_some());
        out.emit_named("TooHigh", bytes);
    });
    bus.resolve_named("Note", |_, bytes, log: &mut Log, _| {
        log.push(format!("too high: {}", bytes[0]));
    })
    .unwrap();
    bus.react_named("TooHigh", Priority(0), |_, bytes, _, out| {
        out.request_named("Note", bytes);
    });

    bus.request_named("Jump", &[2]);
    bus.request_named("Jump", &[9]);
    bus.dispatch(&mut log).unwrap();

    assert_eq!(log, ["jumped 2", "too high: 9"]);
}

#[test]
fn typed_and_named_listeners_share_one_order() {
    let mut bus = Bus::<Log>::new();
    let mut log = Log::new();
    bus.request_codec::<Cast>(encode, decode).unwrap();
    bus.validate(Priority(1), |cast: &Cast, _| cast.0 < 5)
        .unwrap();
    bus.validate_named("Cast", Priority(0), |_, bytes, _| {
        if bytes[0] == 7 { Err("seven") } else { Ok(()) }
    });
    bus.resolve(|cast: &Cast, log: &mut Log, _| log.push(cast.0.to_string()))
        .unwrap();
    bus.react_named("Rejected<Cast>", Priority(0), |no, _, _, out| {
        let reason = no.rejection().and_then(|r| r.reason.clone());
        out.request_named("Note", reason.unwrap_or("none".into()).as_bytes());
    });
    bus.resolve_named("Note", |_, bytes, log: &mut Log, _| {
        log.push(String::from_utf8_lossy(bytes).into_owned());
    })
    .unwrap();

    bus.request(Cast(1)); // from Rust
    bus.request_named("Cast", &[2]); // from elsewhere
    bus.request(Cast(7)); // the named validator goes first
    bus.request(Cast(9));
    bus.dispatch(&mut log).unwrap();

    assert_eq!(log, ["1", "2", "seven", "none"]);
}

#[test]
fn crossing_over_without_a_codec_is_an_error() {
    let mut bus = Bus::<()>::new();
    bus.resolve(|_: &Cast, _, _| {}).unwrap();
    bus.request_named("Cast", &[1]);

    assert!(matches!(
        bus.dispatch(&mut ()),
        Err(DispatchError::NoCodec { .. })
    ));
}
