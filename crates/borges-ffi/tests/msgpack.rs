use borges::{domain::Bus, error::DispatchError, interface::*, model::*};
use serde::{Deserialize, Serialize};

#[derive(Event, Serialize, Deserialize)]
struct Damaged {
    hp_left: u32,
}

#[derive(Request, Serialize, Deserialize)]
struct Cast {
    cost: u32,
}

/// What another language would send and receive: its own types.
#[derive(Serialize, Deserialize)]
struct Foreign {
    cost: u32,
}

#[derive(Deserialize)]
struct ForeignDamaged {
    hp_left: u32,
}

fn bus() -> Bus<Vec<u32>> {
    let mut bus = Bus::new();
    borges_ffi::event::<Damaged, _>(&mut bus).unwrap();
    borges_ffi::request::<Cast, _>(&mut bus).unwrap();
    bus
}

#[test]
fn foreign_code_requests_a_rust_type_and_hears_what_follows() {
    let mut bus = bus();
    let mut paid = Vec::new();
    bus.resolve(|cast: &Cast, paid: &mut Vec<u32>, out| {
        paid.push(cast.cost);
        out.emit(Damaged { hp_left: 3 });
    })
    .unwrap();
    bus.react_named("Damaged", Priority(0), |_, bytes, _, out| {
        let hit: ForeignDamaged = rmp_serde::from_slice(bytes).unwrap();
        if hit.hp_left > 0 {
            let more = rmp_serde::to_vec_named(&Foreign { cost: hit.hp_left });
            out.emit_named("Heard", &more.unwrap());
        }
    });
    let mut observer = bus.observe();

    let bytes = rmp_serde::to_vec_named(&Foreign { cost: 10 }).unwrap();
    bus.request_named("Cast", &bytes);
    bus.dispatch(&mut paid).unwrap();

    assert_eq!(paid, [10]);
    let records = observer.try_read().unwrap();
    let names: Vec<_> = records.iter().map(|r| r.name().to_string()).collect();
    assert_eq!(names, ["Cast", "Validated<Cast>", "Damaged", "Heard"]);
    assert!(records.iter().all(|record| record.bytes().is_some()));
}

#[test]
fn bytes_that_do_not_fit_the_type_are_an_error() {
    let mut bus = bus();
    bus.resolve(|_: &Cast, _, _| {}).unwrap();

    bus.request_named("Cast", &[0xc1]);

    assert!(matches!(
        bus.dispatch(&mut Vec::new()),
        Err(DispatchError::Codec { .. })
    ));
}
