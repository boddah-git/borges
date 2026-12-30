// The types only need to compile.
#![allow(dead_code)]

use borges::model::Event;

#[derive(Event)]
struct Unit;

#[derive(Event)]
struct Tuple(u32);

#[derive(Event)]
enum Door {
    Opened,
    Closed,
}

#[derive(Event)]
struct Changed<T>(T);

fn assert_event<E: Event>() {}

#[test]
fn derive_implements_event() {
    assert_event::<Unit>();
    assert_event::<Tuple>();
    assert_event::<Door>();
    assert_event::<Changed<u32>>();
}
