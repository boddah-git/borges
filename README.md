# Borges

> A deterministic reaction layer for games, written in Rust.

**STATUS**: early design

## Idea

Much of a game is a reaction to something: a hit lands, a counter triggers, a line of dialogue ends, a character enters a zone. Borges handles that layer. You define your own events and domain (health, stats, inventory), and the library decides who hears what, when, and in which order.

It is not a physics engine or a game loop. Continuous simulation stays in your game, which reports the moments that matter as events.

## Concepts

**Concept** | **Meaning**
----------- | -----------
**Event**   | A fact that already happened, such as VitalConsumed. It can't be refused.
**Request** | Something asked for but not done yet, such as CastSpell. One resolver carries it out. Validators can refuse it first.
**Reactor** | A listener that runs in step with the simulation. It reads game state, and can emit events and make requests.
**Observer**| A read-only listener for UI, audio or logs. It reads at its own pace, possibly on another thread.
**Clock**   | Game time, advanced only by your code.

## Guarantees (design goals)

- **Defined order**: Events are dispatched first in, first out, on one thread. Reactors run by priority (lowest first), then by registration order.
- **Defined time**: Scheduled events due at the same instant fire in the order they were scheduled.
- **No lost reactions**: Reactor queues never drop events. Observer history is bounded, and an observer that falls behind is told how much it missed.
- **Traceable chains**: Every event records its cause, its root and its depth.
- **No runaway loops**: Each chain has a configurable limit.

The same build, given the same inputs and clock steps, should produce the same sequence of events. Your reactors must also avoid unseeded randomness, wall-clock time and unordered iteration.
