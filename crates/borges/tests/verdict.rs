use borges::model::{IntoVerdict, Rejection};

#[test]
fn bools_give_no_reason() {
    assert_eq!(true.into_verdict(), Ok(()));
    assert_eq!(false.into_verdict(), Err(Rejection::default()));
}

#[test]
fn errors_become_the_reason() {
    let verdict = Err::<(), _>("not enough mana").into_verdict();

    assert_eq!(
        verdict.map_err(|rejection| rejection.reason),
        Err(Some("not enough mana".to_string()))
    );
}
