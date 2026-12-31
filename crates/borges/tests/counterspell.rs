use borges::{domain::Bus, interface::*, model::*};

#[derive(Event)]
struct SpellDeclared;

#[derive(Request)]
struct CastSpell;

#[derive(Request)]
struct Counterspell;

#[derive(Default)]
struct State {
    charges: u32,
    log: Vec<&'static str>,
}

#[test]
fn one_charge_counters_only_the_first_of_two_casts() {
    let mut bus = Bus::<State>::new();

    bus.react(Priority(0), |_: &SpellDeclared, state, out| {
        if state.charges > 0 {
            out.request(Counterspell);
        } else {
            out.request(CastSpell);
        }
    })
    .unwrap();
    bus.validate(Priority(0), |_: &Counterspell, state| state.charges > 0)
        .unwrap();
    bus.resolve(|_: &Counterspell, state, _| {
        state.charges -= 1;
        state.log.push("countered");
    })
    .unwrap();
    bus.resolve(|_: &CastSpell, state, _| state.log.push("cast"))
        .unwrap();

    let mut state = State {
        charges: 1,
        ..State::default()
    };
    for _ in 0..2 {
        bus.emit(SpellDeclared);
        bus.dispatch(&mut state).unwrap();
    }

    assert_eq!(state.log, ["countered", "cast"]);
}
