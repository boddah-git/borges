//! A mage casts fireballs at you, and you may counter one.
//!
//! Run with `cargo run -p borges-examples --bin duel`.

mod events;
mod listeners;
mod rules;

use borges::{domain::Bus, interface::*, model::Time};

use events::TurnStarted;
use listeners::{Narrator, Player, Turns};
use rules::{Duel, Rules};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut duel = Duel {
        mage_mana: 20,
        your_hp: 20,
        counter_charges: 1,
    };
    let mut bus = Bus::new();
    bus.add(Narrator)?;
    bus.add(Rules)?;
    bus.add(Player)?;
    let turns = bus.add(Turns::default())?;

    bus.schedule_at(Time(1), TurnStarted(1));
    while !turns.borrow().battle_over {
        bus.advance_to(bus.now().after(1), &mut duel)?;
    }
    Ok(())
}
