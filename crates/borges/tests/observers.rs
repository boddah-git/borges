use std::thread;

use borges::{domain::Bus, error::ReadError, interface::*, model::*};

#[derive(Event)]
struct Hit(u32);

#[derive(Request)]
struct Heal;

fn hits(records: &[Record]) -> Vec<u32> {
    records
        .iter()
        .filter_map(|record| record.downcast_ref::<Hit>().map(|hit| hit.0))
        .collect()
}

#[test]
fn observers_see_what_is_dispatched_after_they_join() {
    let mut bus = Bus::<()>::new();
    bus.emit(Hit(1));
    bus.dispatch(&mut ()).unwrap();

    let mut observer = bus.observe();
    bus.emit(Hit(2));
    assert!(
        observer.try_read().unwrap().is_empty(),
        "not dispatched yet"
    );

    bus.dispatch(&mut ()).unwrap();
    assert_eq!(hits(&observer.try_read().unwrap()), [2]);
    assert!(observer.try_read().unwrap().is_empty());
}

#[test]
fn requests_and_their_verdicts_are_observed() {
    let mut bus = Bus::<()>::new();
    bus.resolve(|_: &Heal, _, _| {}).unwrap();
    let mut observer = bus.observe();

    bus.request(Heal);
    bus.dispatch(&mut ()).unwrap();

    let records = observer.try_read().unwrap();
    assert_eq!(records.len(), 2);
    assert!(records[0].is::<Heal>());
    assert!(records[1].is::<Validated<Heal>>());
    assert_eq!(records[1].cause(), Some(records[0].id()));
}

#[test]
fn a_slow_observer_is_told_what_it_missed() {
    let mut bus = Bus::<()>::new().with_history_capacity(2);
    let mut observer = bus.observe();
    for damage in 1..=5 {
        bus.emit(Hit(damage));
    }
    bus.dispatch(&mut ()).unwrap();

    assert!(matches!(
        observer.try_read(),
        Err(ReadError::Gap { missed: 3 })
    ));
    assert_eq!(hits(&observer.try_read().unwrap()), [4, 5]);
}

#[test]
fn another_thread_drains_the_history_then_sees_it_close() {
    let mut bus = Bus::<()>::new();
    let mut observer = bus.observe();
    bus.emit(Hit(7));
    bus.dispatch(&mut ()).unwrap();
    drop(bus);

    let reader = thread::spawn(move || {
        let read = hits(&observer.try_read().unwrap());
        (read, observer.try_read())
    });
    let (read, after) = reader.join().unwrap();

    assert_eq!(read, [7]);
    assert!(matches!(after, Err(ReadError::Closed)));
}
