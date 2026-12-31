use borges::{
    domain::{Outbox, listener},
    interface::*,
    model::Rejected,
};

use crate::events::*;

const COST: u32 = 10;

pub struct Duel {
    pub mage_mana: u32,
    pub your_hp: u32,
    pub counter_charges: u32,
}

pub struct Rules;

#[listener(Duel)]
impl Rules {
    #[on(TurnStarted)]
    fn mage_acts(&mut self, _: &TurnStarted, duel: &Duel, out: &mut Outbox<Duel>) {
        if duel.your_hp > 0 {
            out.emit(SpellDeclared);
        }
    }

    /// The only place that chooses what follows a declaration.
    #[on(SpellDeclared)]
    fn answer_declaration(&mut self, _: &SpellDeclared, duel: &Duel, out: &mut Outbox<Duel>) {
        if duel.counter_charges > 0 {
            out.emit(CounterOffered);
        } else {
            out.request(CastFireball);
        }
    }

    #[validates(CastFireball)]
    fn has_mana(&mut self, _: &CastFireball, duel: &Duel) -> bool {
        duel.mage_mana >= COST
    }

    #[validates(Counterspell)]
    fn has_charge(&mut self, _: &Counterspell, duel: &Duel) -> bool {
        duel.counter_charges > 0
    }

    #[resolves(CastFireball)]
    fn cast(&mut self, _: &CastFireball, duel: &mut Duel, out: &mut Outbox<Duel>) {
        duel.mage_mana -= COST;
        out.emit(FireballLanded);
        out.request(Damage(12));
        out.schedule_at(out.now().after(1), Burned { ticks_left: 1 });
    }

    #[resolves(Counterspell)]
    fn counter(&mut self, _: &Counterspell, duel: &mut Duel, out: &mut Outbox<Duel>) {
        duel.counter_charges -= 1;
        // A countered spell still costs the mage its mana.
        duel.mage_mana = duel.mage_mana.saturating_sub(COST);
        out.emit(Countered);
    }

    #[resolves(Damage)]
    fn damage(&mut self, damage: &Damage, duel: &mut Duel, out: &mut Outbox<Duel>) {
        if duel.your_hp == 0 {
            return;
        }
        duel.your_hp = duel.your_hp.saturating_sub(damage.0);
        out.emit(Damaged {
            hp_left: duel.your_hp,
        });
    }

    #[on(Burned)]
    fn burn(&mut self, burn: &Burned, _: &Duel, out: &mut Outbox<Duel>) {
        out.request(Damage(3));
        if burn.ticks_left > 0 {
            let ticks_left = burn.ticks_left - 1;
            out.schedule_at(out.now().after(1), Burned { ticks_left });
        }
    }

    #[on(Damaged)]
    fn check_defeat(&mut self, hit: &Damaged, _: &Duel, out: &mut Outbox<Duel>) {
        if hit.hp_left == 0 {
            out.emit(BattleEnded { you_won: false });
        }
    }

    #[on(Rejected<CastFireball>)]
    fn check_victory(&mut self, _: &Rejected<CastFireball>, _: &Duel, out: &mut Outbox<Duel>) {
        out.emit(BattleEnded { you_won: true });
    }
}
