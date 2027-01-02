//! The C interface. Bindings in `bindings/` are generated from it by
//! `cargo test -p borges-ffi --test bindings`.
//!
//! The caller of every function here must pass pointers that are either null
//! or valid, a bus that hasn't been freed, and use a bus from one thread at a
//! time. An outbox or message is only valid inside the callback that got it.
#![allow(clippy::missing_safety_doc)]

use std::{
    cell::{Cell, RefCell},
    ffi::{CString, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    rc::Rc,
    slice,
};

use borges::{
    domain::{Bus, Outbox},
    interface::*,
    model::{ChainLimits, Priority, ReactorId, Record, Time, TimerId},
};
use interoptopus::{callback, constant, extra_type, ffi, function, inventory::RustInventory};

#[ffi]
pub const BORGES_OK: i32 = 0;
#[ffi]
pub const BORGES_INVALID_ARGUMENT: i32 = 1;
/// A callback used the bus that is calling it. Use the outbox instead.
#[ffi]
pub const BORGES_BUSY: i32 = 2;
#[ffi]
pub const BORGES_ALREADY_RESOLVED: i32 = 3;
#[ffi]
pub const BORGES_DISPATCH_FAILED: i32 = 4;
#[ffi]
pub const BORGES_CALLBACK_FAILED: i32 = 5;
#[ffi]
pub const BORGES_NOT_FOUND: i32 = 6;
#[ffi]
pub const BORGES_PANICKED: i32 = 7;

#[ffi(opaque)]
pub struct BorgesBus {
    bus: RefCell<Bus<()>>,
    /// Set when a callback returns non-zero.
    failed: Rc<Cell<bool>>,
    last_error: RefCell<CString>,
}

/// Only lives as long as the callback it is given to.
#[ffi(opaque)]
pub struct BorgesOutbox(*mut Outbox<()>);

#[ffi(opaque)]
pub struct BorgesRefusal(Option<Option<String>>);

#[ffi]
pub struct BorgesMessage {
    pub id: u64,
    /// Meaningful only if `has_cause`.
    pub cause: u64,
    pub has_cause: bool,
    pub root: u64,
    pub depth: u32,
    pub time: u64,
    pub name: *const c_char,
    pub data: *const u8,
    pub len: usize,
    /// Why a request was refused, or null.
    pub reason: *const c_char,
}

// Each carries a function, the caller's pointer and how to release it.
callback!(BorgesReactor(message: *const BorgesMessage, outbox: *mut BorgesOutbox) -> i32);
callback!(BorgesValidator(message: *const BorgesMessage, refusal: *mut BorgesRefusal) -> i32);

/// Runs `call` with the C form of a record.
fn with_message<T>(record: &Record, data: &[u8], call: impl FnOnce(&BorgesMessage) -> T) -> T {
    let c_string = |text: String| CString::new(text).unwrap_or_default();
    let name = c_string(record.name().to_string());
    let reason = record
        .rejection()
        .and_then(|rejection| rejection.reason.clone())
        .map(c_string);
    call(&BorgesMessage {
        id: record.id().get(),
        cause: record.cause().map_or(0, |cause| cause.get()),
        has_cause: record.cause().is_some(),
        root: record.root().get(),
        depth: record.depth(),
        time: record.time().0,
        name: name.as_ptr(),
        data: data.as_ptr(),
        len: data.len(),
        reason: reason
            .as_ref()
            .map_or(ptr::null(), |reason| reason.as_ptr()),
    })
}

unsafe fn bytes<'a>(data: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        Some(&[])
    } else if data.is_null() {
        None
    } else {
        // SAFETY: not null, and the caller says it holds `len` bytes.
        Some(unsafe { slice::from_raw_parts(data, len) })
    }
}

unsafe fn write<T>(out: *mut T, value: T) {
    if !out.is_null() {
        // SAFETY: not null, so the caller wants the value there.
        unsafe { out.write(value) }
    }
}

/// The outbox behind the handle given to a callback.
unsafe fn open<'a>(outbox: *mut BorgesOutbox) -> Option<&'a mut Outbox<()>> {
    // SAFETY: null or the handle of the running callback.
    unsafe { outbox.as_mut()?.0.as_mut() }
}

/// Runs `action` on the bus, unless a callback is already inside it.
unsafe fn with_bus(
    bus: *const BorgesBus,
    action: impl FnOnce(&BorgesBus, &mut Bus<()>) -> i32,
) -> i32 {
    // SAFETY: null or a live bus, as the module requires.
    let Some(handle) = (unsafe { bus.as_ref() }) else {
        return BORGES_INVALID_ARGUMENT;
    };
    match handle.bus.try_borrow_mut() {
        // A panic must not unwind into the other language.
        Ok(mut bus) => {
            catch_unwind(AssertUnwindSafe(|| action(handle, &mut bus))).unwrap_or(BORGES_PANICKED)
        }
        Err(_) => BORGES_BUSY,
    }
}

fn new_bus(limits: ChainLimits) -> *mut BorgesBus {
    Box::into_raw(Box::new(BorgesBus {
        bus: RefCell::new(Bus::with_limits(limits)),
        failed: Rc::default(),
        last_error: RefCell::default(),
    }))
}

#[ffi]
pub fn borges_bus_new() -> *mut BorgesBus {
    new_bus(ChainLimits::default())
}

#[ffi]
pub fn borges_bus_new_with_limits(max_depth: u32, max_records: u32) -> *mut BorgesBus {
    new_bus(ChainLimits {
        max_depth,
        max_records,
    })
}

#[ffi]
pub unsafe fn borges_bus_free(bus: *mut BorgesBus) -> i32 {
    // SAFETY: as the module requires.
    let status = unsafe { with_bus(bus, |_, _| BORGES_OK) };
    if status == BORGES_OK {
        // SAFETY: it came from `Box::into_raw` and nothing is using it.
        drop(unsafe { Box::from_raw(bus) });
    }
    status
}

/// The message of the last failed dispatch, valid until the next one.
#[ffi]
pub unsafe fn borges_last_error(bus: *const BorgesBus) -> *const c_char {
    // SAFETY: null or a live bus.
    let Some(handle) = (unsafe { bus.as_ref() }) else {
        return ptr::null();
    };
    handle
        .last_error
        .try_borrow()
        .map_or(ptr::null(), |error| error.as_ptr())
}

#[ffi]
pub unsafe fn borges_react(
    bus: *const BorgesBus,
    name: ffi::CStrPtr,
    priority: i32,
    callback: BorgesReactor,
    id: *mut u64,
) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        let Ok(name) = name.as_str() else {
            return BORGES_INVALID_ARGUMENT;
        };
        with_bus(bus, |handle, bus| {
            let failed = Rc::clone(&handle.failed);
            let reactor = bus.react_named(name, Priority(priority), move |record, data, _, out| {
                let mut outbox = BorgesOutbox(out);
                let status = with_message(record, data, |message| {
                    callback.call_if_some(message, &mut outbox)
                });
                failed.set(failed.get() || status != Some(0));
            });
            write(id, reactor.get());
            BORGES_OK
        })
    }
}

#[ffi]
pub unsafe fn borges_validate(
    bus: *const BorgesBus,
    name: ffi::CStrPtr,
    priority: i32,
    callback: BorgesValidator,
    id: *mut u64,
) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        let Ok(name) = name.as_str() else {
            return BORGES_INVALID_ARGUMENT;
        };
        with_bus(bus, |handle, bus| {
            let failed = Rc::clone(&handle.failed);
            let validator = bus.validate_named(name, Priority(priority), move |record, data, _| {
                let mut refusal = BorgesRefusal(None);
                let status = with_message(record, data, |message| {
                    callback.call_if_some(message, &mut refusal)
                });
                if status != Some(0) {
                    // A validator that broke must not let the request through.
                    failed.set(true);
                    return Err("a validator failed".to_string());
                }
                match refusal.0 {
                    None => Ok(()),
                    Some(reason) => Err(reason.unwrap_or_default()),
                }
            });
            write(id, validator.get());
            BORGES_OK
        })
    }
}

/// Refuses the request being validated. `reason` may be null, and is copied.
#[ffi]
pub unsafe fn borges_refuse(refusal: *mut BorgesRefusal, reason: ffi::CStrPtr) {
    // SAFETY: null or the refusal given to the running validator.
    unsafe {
        if let Some(refusal) = refusal.as_mut() {
            refusal.0 = Some(reason.as_str().ok().map(String::from));
        }
    }
}

#[ffi]
pub unsafe fn borges_resolve(
    bus: *const BorgesBus,
    name: ffi::CStrPtr,
    callback: BorgesReactor,
) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        let Ok(name) = name.as_str() else {
            return BORGES_INVALID_ARGUMENT;
        };
        with_bus(bus, |handle, bus| {
            let failed = Rc::clone(&handle.failed);
            let result = bus.resolve_named(name, move |record, data, _, out| {
                let mut outbox = BorgesOutbox(out);
                let status = with_message(record, data, |message| {
                    callback.call_if_some(message, &mut outbox)
                });
                failed.set(failed.get() || status != Some(0));
            });
            result.map_or(BORGES_ALREADY_RESOLVED, |()| BORGES_OK)
        })
    }
}

/// Removes a reactor or validator.
#[ffi]
pub unsafe fn borges_remove(bus: *const BorgesBus, id: u64) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        with_bus(bus, |_, bus| {
            if bus.remove(ReactorId::from_raw(id)) {
                BORGES_OK
            } else {
                BORGES_NOT_FOUND
            }
        })
    }
}

/// Defines the ways to queue something, once for the bus and once for the
/// outbox.
macro_rules! queue {
    ($on_bus:ident, $on_outbox:ident, $method:ident) => {
        #[ffi]
        pub unsafe fn $on_bus(
            bus: *const BorgesBus,
            name: ffi::CStrPtr,
            data: *const u8,
            len: usize,
            id: *mut u64,
        ) -> i32 {
            // SAFETY: as the module requires.
            unsafe {
                let (Ok(name), Some(data)) = (name.as_str(), bytes(data, len)) else {
                    return BORGES_INVALID_ARGUMENT;
                };
                with_bus(bus, |_, bus| {
                    write(id, bus.$method(name, data).get());
                    BORGES_OK
                })
            }
        }

        #[ffi]
        pub unsafe fn $on_outbox(
            outbox: *mut BorgesOutbox,
            name: ffi::CStrPtr,
            data: *const u8,
            len: usize,
            id: *mut u64,
        ) -> i32 {
            // SAFETY: as the module requires.
            unsafe {
                let (Some(outbox), Ok(name), Some(data)) =
                    (open(outbox), name.as_str(), bytes(data, len))
                else {
                    return BORGES_INVALID_ARGUMENT;
                };
                write(id, outbox.$method(name, data).get());
                BORGES_OK
            }
        }
    };
}

queue!(borges_emit, borges_outbox_emit, emit_named);
queue!(borges_request, borges_outbox_request, request_named);

#[ffi]
pub unsafe fn borges_schedule(
    bus: *const BorgesBus,
    at: u64,
    name: ffi::CStrPtr,
    data: *const u8,
    len: usize,
    timer: *mut u64,
) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        let (Ok(name), Some(data)) = (name.as_str(), bytes(data, len)) else {
            return BORGES_INVALID_ARGUMENT;
        };
        with_bus(bus, |_, bus| {
            write(timer, bus.schedule_named_at(Time(at), name, data).get());
            BORGES_OK
        })
    }
}

#[ffi]
pub unsafe fn borges_outbox_schedule(
    outbox: *mut BorgesOutbox,
    at: u64,
    name: ffi::CStrPtr,
    data: *const u8,
    len: usize,
    timer: *mut u64,
) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        let (Some(outbox), Ok(name), Some(data)) = (open(outbox), name.as_str(), bytes(data, len))
        else {
            return BORGES_INVALID_ARGUMENT;
        };
        write(timer, outbox.schedule_named_at(Time(at), name, data).get());
        BORGES_OK
    }
}

#[ffi]
pub unsafe fn borges_cancel(bus: *const BorgesBus, timer: u64) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        with_bus(bus, |_, bus| {
            if bus.cancel(TimerId::from_raw(timer)) {
                BORGES_OK
            } else {
                BORGES_NOT_FOUND
            }
        })
    }
}

#[ffi]
pub unsafe fn borges_outbox_cancel(outbox: *mut BorgesOutbox, timer: u64) -> i32 {
    // SAFETY: as the module requires.
    let Some(outbox) = (unsafe { open(outbox) }) else {
        return BORGES_INVALID_ARGUMENT;
    };
    if outbox.cancel(TimerId::from_raw(timer)) {
        BORGES_OK
    } else {
        BORGES_NOT_FOUND
    }
}

#[ffi]
pub unsafe fn borges_now(bus: *const BorgesBus, time: *mut u64) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        with_bus(bus, |_, bus| {
            write(time, bus.now().0);
            BORGES_OK
        })
    }
}

/// Dispatches, then reports what went wrong, if anything.
fn run(handle: &BorgesBus, result: Result<(), borges::error::DispatchError>) -> i32 {
    let callback_failed = handle.failed.replace(false);
    let (status, message) = match result {
        Err(error) => (BORGES_DISPATCH_FAILED, error.to_string()),
        Ok(()) if callback_failed => (BORGES_CALLBACK_FAILED, "a callback failed".into()),
        Ok(()) => return BORGES_OK,
    };
    if let Ok(mut last) = handle.last_error.try_borrow_mut() {
        *last = CString::new(message).unwrap_or_default();
    }
    status
}

#[ffi]
pub unsafe fn borges_dispatch(bus: *const BorgesBus) -> i32 {
    // SAFETY: as the module requires.
    unsafe { with_bus(bus, |handle, bus| run(handle, bus.dispatch(&mut ()))) }
}

#[ffi]
pub unsafe fn borges_advance_to(bus: *const BorgesBus, time: u64) -> i32 {
    // SAFETY: as the module requires.
    unsafe {
        with_bus(bus, |handle, bus| {
            run(handle, bus.advance_to(Time(time), &mut ()))
        })
    }
}

/// Everything the bindings are generated from. A new function goes here too.
#[must_use]
pub fn inventory() -> RustInventory {
    RustInventory::new()
        .register(extra_type!(BorgesMessage))
        .register(constant!(BORGES_OK))
        .register(constant!(BORGES_INVALID_ARGUMENT))
        .register(constant!(BORGES_BUSY))
        .register(constant!(BORGES_ALREADY_RESOLVED))
        .register(constant!(BORGES_DISPATCH_FAILED))
        .register(constant!(BORGES_CALLBACK_FAILED))
        .register(constant!(BORGES_NOT_FOUND))
        .register(constant!(BORGES_PANICKED))
        .register(function!(borges_bus_new))
        .register(function!(borges_bus_new_with_limits))
        .register(function!(borges_bus_free))
        .register(function!(borges_last_error))
        .register(function!(borges_react))
        .register(function!(borges_validate))
        .register(function!(borges_refuse))
        .register(function!(borges_resolve))
        .register(function!(borges_remove))
        .register(function!(borges_emit))
        .register(function!(borges_request))
        .register(function!(borges_schedule))
        .register(function!(borges_cancel))
        .register(function!(borges_now))
        .register(function!(borges_outbox_emit))
        .register(function!(borges_outbox_request))
        .register(function!(borges_outbox_schedule))
        .register(function!(borges_outbox_cancel))
        .register(function!(borges_dispatch))
        .register(function!(borges_advance_to))
        .validate()
}
