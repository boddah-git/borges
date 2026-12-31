use borges::{domain::Bus, interface::*, model::*};

#[derive(Event)]
struct Alarm(u32);

type Rang = Vec<(u32, u64)>;

#[derive(Request)]
struct Note(u32, u64);

fn bus() -> Bus<Rang> {
    let mut bus = Bus::new();
    bus.react(Priority(0), |alarm: &Alarm, _, out| {
        let now = out.now().0;
        out.request(Note(alarm.0, now));
    })
    .unwrap();
    bus.resolve(|note: &Note, rang: &mut Rang, _| rang.push((note.0, note.1)))
        .unwrap();
    bus
}

#[test]
fn timers_fire_by_time_then_scheduling_order_unless_canceled() {
    let mut bus = bus();
    let mut rang = Rang::new();
    bus.schedule_at(Time(5), Alarm(1));
    bus.schedule_at(Time(2), Alarm(2));
    let canceled = bus.schedule_at(Time(3), Alarm(3));
    bus.schedule_at(Time(5), Alarm(4));
    bus.schedule_at(Time(9), Alarm(5));

    assert!(bus.cancel(canceled));
    assert!(!bus.cancel(canceled));
    bus.advance_to(Time(5), &mut rang).unwrap();

    assert_eq!(rang, [(2, 2), (1, 5), (4, 5)]);
    assert_eq!(bus.now(), Time(5));
}

#[test]
fn a_timer_for_the_present_waits_for_the_next_advance() {
    let mut bus = bus();
    let mut rang = Rang::new();
    bus.react(Priority(1), |alarm: &Alarm, _, out| {
        out.schedule_at(out.now(), Alarm(alarm.0 + 1));
    })
    .unwrap();
    bus.schedule_at(Time(0), Alarm(1));

    bus.advance_to(Time(0), &mut rang).unwrap();
    assert_eq!(rang, [(1, 0)]);

    bus.advance_to(Time(0), &mut rang).unwrap();
    assert_eq!(rang, [(1, 0), (2, 0)]);
}
