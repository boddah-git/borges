use borges::{domain::Bus, interface::*, model::*};
use borges_ffi::{CodecError, Registry};
use serde::{Deserialize, Serialize};

#[derive(Event, Serialize, Deserialize)]
struct Damaged {
    hp_left: u32,
}

#[derive(Request, Serialize, Deserialize)]
struct Cast {
    cost: u32,
}

/// What another language would send: the same field names, its own type.
#[derive(Serialize)]
struct ForeignCast {
    cost: u32,
}

#[derive(Deserialize)]
struct ForeignVerdict {
    request: ForeignCost,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct ForeignCost {
    cost: u32,
}

fn registry() -> Registry<()> {
    let mut registry = Registry::new();
    registry.event::<Damaged>().unwrap();
    registry.request::<Cast>().unwrap();
    registry
}

#[test]
fn a_request_goes_in_as_bytes_and_its_verdict_comes_out_as_bytes() {
    let registry = registry();
    let mut bus = Bus::<()>::new();
    bus.validate(Priority(0), |_: &Cast, _| Err::<(), _>("silenced"))
        .unwrap();
    bus.resolve(|_: &Cast, _, _| {}).unwrap();
    let mut observer = bus.observe();

    let bytes = rmp_serde::to_vec_named(&ForeignCast { cost: 10 }).unwrap();
    registry.send(&mut bus, "Cast", &bytes).unwrap();
    bus.dispatch(&mut ()).unwrap();

    let records = observer.try_read().unwrap();
    let rejected = registry.encode(&records[1]).unwrap();
    let verdict: ForeignVerdict = rmp_serde::from_slice(&rejected).unwrap();
    assert_eq!(records[1].name().to_string(), "Rejected<Cast>");
    assert_eq!(verdict.request.cost, 10);
    assert_eq!(verdict.reason.as_deref(), Some("silenced"));
}

#[test]
fn bad_input_is_reported_and_nothing_is_queued() {
    let registry = registry();
    let mut bus = Bus::<()>::new();
    let mut observer = bus.observe();

    assert!(matches!(
        registry.send(&mut bus, "Nope", &[]),
        Err(CodecError::UnknownName { .. })
    ));
    assert!(matches!(
        registry.send(&mut bus, "Damaged", &[0xc1]),
        Err(CodecError::Decode(_))
    ));
    bus.dispatch(&mut ()).unwrap();
    assert!(observer.try_read().unwrap().is_empty());
}

#[test]
fn a_name_is_registered_once() {
    let mut registry = registry();

    assert!(matches!(
        registry.event::<Damaged>(),
        Err(CodecError::NameTaken { name: "Damaged" })
    ));
}
