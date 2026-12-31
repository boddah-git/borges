use borges::{domain::Bus, error::*, interface::*, model::*};

#[derive(Event)]
struct DoorOpened;

#[derive(Request)]
#[request(name = "OpenDoor")]
struct OpenTheDoor;

#[test]
fn names_default_to_the_type_and_can_be_overridden() {
    assert_eq!(DoorOpened::NAME, "DoorOpened");
    assert_eq!(OpenTheDoor::NAME, "OpenDoor");
}

#[test]
fn records_carry_their_names() {
    let mut bus = Bus::<()>::new();
    bus.resolve(|_: &OpenTheDoor, _, out| {
        out.emit(DoorOpened);
    })
    .unwrap();
    let mut observer = bus.observe();

    bus.request(OpenTheDoor);
    bus.dispatch(&mut ()).unwrap();

    let names: Vec<String> = observer
        .try_read()
        .unwrap()
        .iter()
        .map(|record| record.name().to_string())
        .collect();
    assert_eq!(names, ["OpenDoor", "Validated<OpenDoor>", "DoorOpened"]);
}

mod other {
    use borges::model::Event;

    #[derive(Event)]
    pub struct DoorOpened;
}

#[test]
fn a_second_type_with_the_same_name_is_rejected() {
    let mut bus = Bus::<()>::new();
    bus.react(Priority(0), |_: &DoorOpened, _, _| {}).unwrap();

    let registered = bus.react(Priority(0), |_: &other::DoorOpened, _, _| {});
    assert!(matches!(registered, Err(RegisterError::NameTaken { .. })));

    bus.emit(other::DoorOpened);
    assert!(matches!(
        bus.dispatch(&mut ()),
        Err(DispatchError::NameTaken { .. })
    ));
}
