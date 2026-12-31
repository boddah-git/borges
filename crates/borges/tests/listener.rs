use std::fmt::Display;

use borges::{
    domain::{Bus, Outbox, listener},
    interface::*,
    model::*,
};

#[derive(Event)]
struct Opened;
#[derive(Event)]
struct Closed;
#[derive(Request)]
struct Toggle;

impl Display for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("opened")
    }
}
impl Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("closed")
    }
}

#[derive(Default)]
struct Scribe(Vec<String>);

#[listener]
impl Scribe {
    #[on(Opened, Closed)]
    fn write<E: Display>(&mut self, event: &E) {
        self.0.push(event.to_string());
    }
}

struct Door;

#[listener(bool)]
impl Door {
    #[validates(Toggle)]
    fn unlocked(&mut self, _: &Toggle) -> bool {
        true
    }

    #[resolves(Toggle)]
    fn toggle(&mut self, _: &Toggle, open: &mut bool, out: &mut Outbox<bool>) {
        *open = !*open;
        if *open {
            out.emit(Opened);
        } else {
            out.emit(Closed);
        }
    }
}

#[test]
fn marked_methods_are_registered_and_share_their_value() {
    let mut bus = Bus::new();
    bus.add(Door).unwrap();
    let scribe = bus.add(Scribe::default()).unwrap();
    let mut open = false;

    bus.request(Toggle);
    bus.request(Toggle);
    bus.dispatch(&mut open).unwrap();

    assert_eq!(scribe.borrow().0, ["opened", "closed"]);
    assert!(bus.add(Door).is_err(), "Toggle already has a resolver");
}
