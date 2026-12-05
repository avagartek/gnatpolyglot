//
//  Copyright (C) 2026, AdaCore
//  SPDX-License-Identifier: Apache-2.0
//

//! Support for Rust closures passed to Ada for one proxy call.

use super::exceptions::{record_callback_error, AdaException, ExceptionFactory};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

/// The C-compatible Ada2Proxy callback descriptor.
#[doc(hidden)]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallbackData {
    addr: *const c_void,
    data: *const c_void,
    extra: *const c_void,
}

thread_local! {
    // Only the address is used. Each thread has its own non-zero-sized token.
    static THREAD_TOKEN: Cell<u8> = const { Cell::new(0) };
}

fn thread_token() -> *const c_void {
    THREAD_TOKEN.with(|token| ptr::from_ref(token).cast())
}

/// A stack-local closure and its invocation state.
#[doc(hidden)]
pub struct CallbackState<F> {
    closure: RefCell<F>,
    panicked: Cell<bool>,
}

impl<F> CallbackState<F> {
    pub fn new(closure: F) -> Self {
        Self {
            closure: RefCell::new(closure),
            panicked: Cell::new(false),
        }
    }

    /// The generated wrapper keeps this state alive throughout the proxy call.
    pub fn data(&self, trampoline: *const c_void) -> CallbackData {
        CallbackData {
            addr: trampoline,
            data: ptr::from_ref(self).cast(),
            extra: thread_token(),
        }
    }
}

/// Accept either a plain return value or an Ada error from a callback.
#[doc(hidden)]
pub trait CallbackReturn<T> {
    fn into_result(self) -> Result<T, AdaException>;
}

impl<T> CallbackReturn<T> for T {
    fn into_result(self) -> Result<T, AdaException> {
        Ok(self)
    }
}

impl<T> CallbackReturn<T> for Result<T, AdaException> {
    fn into_result(self) -> Result<T, AdaException> {
        self
    }
}

fn panic_error(payload: Box<dyn Any + Send>) -> AdaException {
    let payload = match payload.downcast::<String>() {
        Ok(message) => {
            return AdaException::program_error(format!("Rust callback panicked: {message}"));
        }
        Err(payload) => payload,
    };
    match payload.downcast::<&'static str>() {
        Ok(message) => AdaException::program_error(format!("Rust callback panicked: {message}")),
        Err(payload) => {
            // An arbitrary panic payload can have a panicking destructor.
            mem::forget(payload);
            AdaException::program_error("Rust callback panicked")
        }
    }
}

/// Run the closure and translate a failure to an Ada exception occurrence.
///
/// # Safety
/// The descriptor must be backed by a live `CallbackState<F>` on its creating
/// thread. Once the proxy call returns, both the descriptor and the Ada
/// trampoline that refers to it are invalid.
#[doc(hidden)]
pub unsafe fn invoke<F, Raw: Default>(
    data: CallbackData,
    factories: &[ExceptionFactory],
    call: impl FnOnce(&mut F) -> Result<Raw, AdaException>,
) -> Raw {
    let result = if data.extra != thread_token() {
        Err(AdaException::program_error("Rust callback invoked on a different thread"))
    } else {
        let state = unsafe { &*data.data.cast::<CallbackState<F>>() };
        if state.panicked.get() {
            Err(AdaException::program_error("Rust callback previously panicked"))
        } else {
            match catch_unwind(AssertUnwindSafe(|| {
                let mut closure = state.closure.try_borrow_mut().map_err(|_| {
                    AdaException::program_error("Rust callback is already running")
                })?;
                call(&mut closure)
            })) {
                Ok(result) => result,
                Err(payload) => {
                    state.panicked.set(true);
                    Err(panic_error(payload))
                }
            }
        }
    };
    match result {
        Ok(value) => value,
        Err(error) => {
            unsafe { record_callback_error(&error, factories) };
            Raw::default()
        }
    }
}
