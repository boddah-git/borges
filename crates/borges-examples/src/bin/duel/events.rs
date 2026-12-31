use std::fmt::{Display, Formatter, Result};

use borges::model::{Event, Request};

#[derive(Event)]
pub struct TurnStarted(pub u64);
#[derive(Event)]
pub struct SpellDeclared;
#[derive(Event)]
pub struct CounterOffered;
#[derive(Event)]
pub struct FireballLanded;
#[derive(Event)]
pub struct Countered;
#[derive(Event)]
pub struct Burned {
    pub ticks_left: u32,
}
#[derive(Event)]
pub struct Damaged {
    pub hp_left: u32,
}
#[derive(Event)]
pub struct BattleEnded {
    pub you_won: bool,
}

#[derive(Request)]
pub struct CastFireball;
#[derive(Request)]
pub struct Counterspell;
#[derive(Request)]
pub struct Damage(pub u32);

impl Display for TurnStarted {
    fn fmt(&self, f: &mut Formatter) -> Result {
        write!(f, "\n-- Turn {} --", self.0)
    }
}
impl Display for SpellDeclared {
    fn fmt(&self, f: &mut Formatter) -> Result {
        f.write_str("The mage starts casting a fireball.")
    }
}
impl Display for FireballLanded {
    fn fmt(&self, f: &mut Formatter) -> Result {
        f.write_str("The fireball hits you!")
    }
}
impl Display for Countered {
    fn fmt(&self, f: &mut Formatter) -> Result {
        f.write_str("You counter it.")
    }
}
impl Display for Burned {
    fn fmt(&self, f: &mut Formatter) -> Result {
        f.write_str("You are burning.")
    }
}
impl Display for Damaged {
    fn fmt(&self, f: &mut Formatter) -> Result {
        write!(f, "  HP: {}", self.hp_left)
    }
}
impl Display for BattleEnded {
    fn fmt(&self, f: &mut Formatter) -> Result {
        f.write_str(if self.you_won {
            "\nThe mage is spent. You win!"
        } else {
            "\nYou fall. The mage wins."
        })
    }
}
