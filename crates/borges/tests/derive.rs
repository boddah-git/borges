// The types only need to compile.
#![allow(dead_code)]

use borges::model::{Event, Request};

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

#[derive(Request)]
struct OpenDoor;

fn assert_event<E: Event>() {}
fn assert_request<R: Request>() {}

#[test]
fn derive_implements_event() {
    assert_event::<Unit>();
    assert_event::<Tuple>();
    assert_event::<Door>();
    assert_event::<Changed<u32>>();
}

#[test]
fn derive_implements_request() {
    assert_request::<OpenDoor>();
}
