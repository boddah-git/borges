use std::{fmt::Display, io};

use borges::{
    domain::{Outbox, listener},
    interface::*,
};

use crate::{events::*, rules::Duel};

pub struct Narrator;

#[listener]
impl Narrator {
    #[on(
        TurnStarted,
        SpellDeclared,
        FireballLanded,
        Countered,
        Burned,
        Damaged,
        BattleEnded
    )]
    fn narrate<E: Display>(&mut self, event: &E) {
        println!("{event}");
    }
}

pub struct Player;

#[listener(Duel)]
impl Player {
    #[on(CounterOffered)]
    fn offer_counter(&mut self, _: &CounterOffered, duel: &Duel, out: &mut Outbox<Duel>) {
        println!("Counter it? ({} left) [y/N]", duel.counter_charges);
        let mut answer = String::new();
        // No answer counts as no.
        let read = io::stdin().read_line(&mut answer);
        if read.is_ok() && answer.trim().eq_ignore_ascii_case("y") {
            out.request(Counterspell);
        } else {
            out.request(CastFireball);
        }
    }
}

#[derive(Default)]
pub struct Turns {
    pub battle_over: bool,
}

#[listener(Duel)]
impl Turns {
    /// A turn is over once the spell has landed or been countered.
    #[on(FireballLanded, Countered)]
    fn next_turn<E>(&mut self, _: &E, _: &Duel, out: &mut Outbox<Duel>) {
        let next = out.now().after(1);
        out.schedule_at(next, TurnStarted(next.0));
    }

    #[on(BattleEnded)]
    fn on_battle_ended(&mut self, _: &BattleEnded) {
        self.battle_over = true;
    }
}
