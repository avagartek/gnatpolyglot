//
//  Copyright (C) 2026, AdaCore
//  SPDX-License-Identifier: Apache-2.0
//

//! Errors recorded by an Ada2Proxy exception handler.

use super::arrays::ArrayData;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::fmt;
use std::mem::ManuallyDrop;
use std::ptr::{self, NonNull};
use std::sync::Arc;

/// The identity of an exception reported by Ada.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum AdaExceptionKind {
    ConstraintError,
    ProgramError,
    StorageError,
    TaskingError,
    /// A declaration identified by its qualified name in the proxy.
    Declared(&'static str),
    /// An exception that the proxy could not identify.
    Unknown,
}

/// An Ada error with an owned message and, when captured, its saved occurrence.
#[derive(Clone)]
pub struct AdaException {
    id: c_int,
    kind: AdaExceptionKind,
    message: String,
    occurrence: Option<Arc<SavedOccurrence>>,
}

impl AdaException {
    /// Create a `Program_Error` to report from a Rust callback.
    pub fn program_error(message: impl Into<String>) -> Self {
        Self {
            id: -3,
            kind: AdaExceptionKind::ProgramError,
            message: message.into(),
            occurrence: None,
        }
    }

    /// The proxy's numeric identifier. Zero is reserved for unidentified exceptions.
    /// Identifiers of declared exceptions are specific to the proxy build.
    pub fn id(&self) -> c_int {
        self.id
    }

    /// The predefined exception, declared exception name, or unknown kind.
    pub fn kind(&self) -> AdaExceptionKind {
        self.kind
    }

    /// The predefined or qualified name, when the proxy identified the exception.
    pub fn name(&self) -> Option<&'static str> {
        match self.kind {
            AdaExceptionKind::ConstraintError => Some("CONSTRAINT_ERROR"),
            AdaExceptionKind::ProgramError => Some("PROGRAM_ERROR"),
            AdaExceptionKind::StorageError => Some("STORAGE_ERROR"),
            AdaExceptionKind::TaskingError => Some("TASKING_ERROR"),
            AdaExceptionKind::Declared(name) => Some(name),
            AdaExceptionKind::Unknown => None,
        }
    }

    /// The message supplied by Ada up to the first NUL, with invalid UTF-8 replaced.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Debug for AdaException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdaException")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("message", &self.message)
            .finish()
    }
}

impl PartialEq for AdaException {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.kind == other.kind && self.message == other.message
    }
}

impl Eq for AdaException {}

impl fmt::Display for AdaException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(name) = self.name() {
            f.write_str(name)?;
        } else {
            write!(f, "Ada exception (ID {})", self.id)?;
        }
        if !self.message.is_empty() {
            write!(f, ": {}", self.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for AdaException {}

// Layout shared with gnatpolyglot.h and the Ada GNATpolyglot package.
#[repr(C)]
#[derive(Clone, Copy)]
struct ExceptionInformation {
    kind: c_int,
    message: *const c_char,
    occurrence: *mut c_void,
    clear: Option<unsafe extern "C" fn(*mut Kernel)>,
}

#[repr(C)]
struct Kernel {
    exception: ExceptionInformation,
}

extern "C" {
    fn gnatpolyglot_get_kernel() -> *mut Kernel;
    fn clear_last_exception(kernel: *mut Kernel);
    fn gnatpolyglot__ada__exceptions__copy_exception_occurrence(
        source: *mut c_void,
    ) -> *mut c_void;
    fn gnatpolyglot__ada__exceptions__free_exception_occurence(occurrence: *mut c_void);
    fn gnatpolyglot__ada__exceptions__create_exception_occurence(kind: c_int) -> *mut c_void;
    fn gnatpolyglot__ada__exceptions__create_exception_occurence_message(
        kind: c_int,
        message: ArrayData,
    ) -> *mut c_void;
}

struct SavedOccurrence(NonNull<c_void>);

// GNAT's Save_Occurrence detaches the snapshot from the unwinder. The saved
// occurrence is immutable until released and uses the hosted Ada runtime's
// thread-safe allocator. Ada only consumes an owned occurrence or a fresh copy.
unsafe impl Send for SavedOccurrence {}
unsafe impl Sync for SavedOccurrence {}

impl SavedOccurrence {
    fn transfer_to_ada(occurrence: Arc<Self>) -> Option<NonNull<c_void>> {
        match Arc::try_unwrap(occurrence) {
            Ok(unique) => Some(ManuallyDrop::new(unique).0),
            Err(shared) => NonNull::new(unsafe {
                gnatpolyglot__ada__exceptions__copy_exception_occurrence(shared.0.as_ptr())
            }),
        }
    }
}

impl Drop for SavedOccurrence {
    fn drop(&mut self) {
        unsafe { gnatpolyglot__ada__exceptions__free_exception_occurence(self.0.as_ptr()) };
    }
}

/// Constructors exported by Ada2Proxy for a declared exception.
#[doc(hidden)]
pub struct ExceptionFactory {
    pub id: c_int,
    pub name: &'static str,
    pub create: unsafe extern "C" fn() -> *mut c_void,
    pub create_with_message: unsafe extern "C" fn(ArrayData) -> *mut c_void,
}

/// Leave an occurrence for the Ada upcall handler to consume.
pub(super) unsafe fn record_callback_error(mut error: AdaException, factories: &[ExceptionFactory]) {
    let original = error.occurrence.take().and_then(SavedOccurrence::transfer_to_ada);
    let (kind, occurrence) = match original {
        Some(original) => (error.id, original.as_ptr()),
        None => unsafe { reconstruct_callback_error(&error, factories) },
    };
    let kernel = unsafe { gnatpolyglot_get_kernel() };
    unsafe {
        clear_last_exception(kernel);
        (*kernel).exception = ExceptionInformation {
            kind,
            // The Ada upcall takes ownership of the occurrence, which already
            // contains the message. There is no separate C string to release.
            message: ptr::null(),
            occurrence,
            clear: Some(clear_last_exception),
        };
    }
}

unsafe fn reconstruct_callback_error(
    error: &AdaException,
    factories: &[ExceptionFactory],
) -> (c_int, *mut c_void) {
    let factory = match error.kind {
        AdaExceptionKind::Declared(name) => factories.iter().find(|factory| factory.name == name),
        _ => None,
    };
    let mut kind = match error.kind {
        AdaExceptionKind::Declared(_) => factory.map_or(0, |factory| factory.id),
        _ => error.id,
    };
    let message = error.message.as_bytes();
    // These Ada constructors copy the message into the occurrence. The C ABI
    // descriptor can therefore borrow the Rust string for just this call.
    let descriptor = ArrayData {
        begin: 1,
        end: message.len().min(c_int::MAX as usize) as c_int,
        data: message.as_ptr().cast_mut().cast(),
    };
    let mut occurrence = unsafe {
        match (factory, message.is_empty()) {
            (Some(factory), true) => (factory.create)(),
            (Some(factory), false) => (factory.create_with_message)(descriptor),
            (None, true) => gnatpolyglot__ada__exceptions__create_exception_occurence(kind),
            (None, false) => {
                gnatpolyglot__ada__exceptions__create_exception_occurence_message(kind, descriptor)
            }
        }
    };
    if occurrence.is_null() {
        kind = -3;
        occurrence = unsafe { gnatpolyglot__ada__exceptions__create_exception_occurence(kind) };
    }
    (kind, occurrence)
}

/// Calls one proxy entry point and captures its recorded exception, if any.
///
/// # Safety
/// The linked library must use GNATpolyglot's Ada exception kernel ABI. Its
/// clear function must release the message even after the saved occurrence
/// has been detached. The closure must invoke a single guarded proxy call
/// on the current thread and return a valid raw C ABI value even on failure.
/// Convert it into references or owning wrappers only after success.
#[doc(hidden)]
pub unsafe fn capture<T: Copy>(
    call: impl FnOnce() -> T,
    declarations: &'static [(c_int, &'static str)],
) -> Result<T, AdaException> {
    let kernel = unsafe { gnatpolyglot_get_kernel() };

    // A caller of an unchecked binding can leave an exception in this slot.
    // Clear it before the call so it cannot be attributed to this entry point.
    let previous = unsafe { (*kernel).exception };
    if !previous.occurrence.is_null() {
        let clear = previous.clear.expect("missing Ada exception cleanup function");
        unsafe { clear(kernel) };
    }

    let value = call();
    let exception = unsafe { (*kernel).exception };
    let Some(occurrence) = NonNull::new(exception.occurrence) else {
        return Ok(value);
    };

    let id = exception.kind;
    let clear = exception.clear.expect("missing Ada exception cleanup function");
    let message = if exception.message.is_null() {
        String::new()
    } else {
        // Copy the C string before the clear callback releases it.
        unsafe { CStr::from_ptr(exception.message) }
            .to_string_lossy()
            .into_owned()
    };
    let occurrence = Some(Arc::new(SavedOccurrence(occurrence)));
    unsafe {
        // Detach the saved occurrence before clearing the kernel, as in the
        // C++ and Java backends. Rust now owns the occurrence.
        (*kernel).exception.occurrence = ptr::null_mut();
        clear(kernel);
    }

    let kind = match id {
        -4 => AdaExceptionKind::ConstraintError,
        -3 => AdaExceptionKind::ProgramError,
        -2 => AdaExceptionKind::StorageError,
        -1 => AdaExceptionKind::TaskingError,
        _ => declarations
            .iter()
            .find(|&&(candidate, _)| candidate == id)
            .map(|&(_, name)| AdaExceptionKind::Declared(name))
            .unwrap_or(AdaExceptionKind::Unknown),
    };
    Err(AdaException { id, kind, message, occurrence })
}
