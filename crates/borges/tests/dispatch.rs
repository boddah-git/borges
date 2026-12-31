use borges::{domain::Bus, error::*, interface::*, model::*};

#[derive(Event)]
struct Ping;

#[derive(Request)]
struct Spend(u32);

type Log = Vec<String>;

#[derive(Request)]
struct Write(String);

/// A bus whose `Write` requests append to the log.
fn logging_bus() -> Bus<Log> {
    let mut bus = Bus::new();
    bus.resolve(|write: &Write, log: &mut Log, _| log.push(write.0.clone()))
        .unwrap();
    bus
}

#[test]
fn reactors_run_by_priority_then_registration() {
    let mut bus = logging_bus();
    let mut log = Log::new();
    for (priority, name) in [(1, "late"), (0, "first"), (0, "second")] {
        bus.react(Priority(priority), move |_: &Ping, _, out| {
            out.request(Write(name.into()));
        })
        .unwrap();
    }

    bus.emit(Ping);
    bus.dispatch(&mut log).unwrap();

    assert_eq!(log, ["first", "second", "late"]);
}

#[test]
fn a_refused_request_is_not_resolved_and_says_why() {
    let mut bus = logging_bus();
    let mut log = Log::new();
    bus.validate(Priority(0), |spend: &Spend, _| {
        if spend.0 == 0 {
            Ok(())
        } else {
            Err("too expensive")
        }
    })
    .unwrap();
    bus.resolve(|_: &Spend, log, _| log.push("resolved".into()))
        .unwrap();
    bus.react(Priority(0), |no: &Rejected<Spend>, _, out| {
        out.request(Write(no.rejection.reason.clone().unwrap_or_default()));
    })
    .unwrap();

    bus.request(Spend(5));
    bus.dispatch(&mut log).unwrap();

    assert_eq!(log, ["too expensive"]);
}

#[test]
fn registering_and_resolving_errors_are_reported() {
    let mut bus = Bus::<Log>::new();
    let mut log = Log::new();

    bus.request(Spend(1));
    assert!(matches!(
        bus.dispatch(&mut log),
        Err(DispatchError::Unresolved { .. })
    ));

    bus.resolve(|_: &Spend, _, _| {}).unwrap();
    assert!(bus.resolve(|_: &Spend, _, _| {}).is_err());
}

#[test]
fn both_chain_limits_stop_a_loop_and_leave_the_bus_usable() {
    for (limits, expected) in [
        (
            ChainLimits {
                max_depth: 3,
                max_records: 100,
            },
            Limit::Depth,
        ),
        (
            ChainLimits {
                max_depth: 100,
                max_records: 3,
            },
            Limit::Records,
        ),
    ] {
        let mut bus = Bus::<()>::with_limits(limits);
        let looping = bus
            .react(Priority(0), |_: &Ping, _, out| {
                out.emit(Ping);
            })
            .unwrap();

        bus.emit(Ping);
        let error = bus.dispatch(&mut ()).unwrap_err();
        assert!(matches!(error, DispatchError::ChainLimit { limit, .. } if limit == expected));

        assert!(bus.remove(looping));
        bus.emit(Ping);
        assert!(bus.dispatch(&mut ()).is_ok());
    }
}
