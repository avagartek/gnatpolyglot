//
//  Copyright (C) 2026, AdaCore
//  SPDX-License-Identifier: Apache-2.0
//

//! Typed handles for Ada access values.

use super::arrays::{ArrayData, PolyglotArray, PolyglotArrayElement};
use super::strings::PolyglotString;
use std::ffi::c_void;
use std::marker::PhantomData;
use std::mem::{forget, ManuallyDrop};
use std::ptr;

/// Who is responsible for freeing the designated allocation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AccessOwner {
    /// The proxy did not identify an owner.
    Unknown,
    /// A Rust wrapper owns the target and is still borrowed by this handle.
    Borrowed,
    /// This handle releases the target when dropped.
    User,
    /// The Ada library controls the allocation.
    Library,
    /// The designated storage is static.
    Static,
}

/// Raw Ada2Proxy representations used by generated bindings.
#[doc(hidden)]
pub trait AccessRepr: Copy {
    fn null() -> Self;
    fn address(self) -> *mut c_void;
}

impl AccessRepr for *mut c_void {
    fn null() -> Self {
        ptr::null_mut()
    }

    fn address(self) -> *mut c_void {
        self
    }
}

impl AccessRepr for ArrayData {
    fn null() -> Self {
        Self { begin: 1, end: 0, data: ptr::null_mut() }
    }

    fn address(self) -> *mut c_void {
        self.data
    }
}

/// Conversion between a binding's wrapper type and its Ada2Proxy representation.
///
/// # Safety
/// The representation must match the proxy ABI. Reconstituting a wrapper must
/// preserve the designated object and only release it if the wrapper is dropped.
#[doc(hidden)]
pub unsafe trait AccessTarget: Sized {
    type Raw: AccessRepr;

    fn access_raw(&self) -> Self::Raw;

    /// # Safety
    /// The raw value must designate a valid object of this type. Dropping the
    /// result requires ownership of its allocation.
    unsafe fn from_access_raw(raw: Self::Raw) -> Self;
}

unsafe impl<T: PolyglotArrayElement> AccessTarget for PolyglotArray<T> {
    type Raw = ArrayData;

    fn access_raw(&self) -> ArrayData {
        self.raw()
    }

    unsafe fn from_access_raw(raw: ArrayData) -> Self {
        unsafe { Self::from_raw(raw) }
    }
}

unsafe impl AccessTarget for PolyglotString {
    type Raw = ArrayData;

    fn access_raw(&self) -> ArrayData {
        self.raw()
    }

    unsafe fn from_access_raw(raw: ArrayData) -> Self {
        unsafe { Self::from_raw(raw) }
    }
}

/// A non-null Ada access value. A nullable access value is `Option<AdaAccess<'_, T>>`.
///
/// The lifetime tracks values borrowed from a Rust wrapper. Ada can invalidate
/// a library-owned handle independently of that lifetime, so using its target
/// requires checking liveness and aliasing.
pub struct AdaAccess<'a, T: AccessTarget> {
    raw: T::Raw,
    owner: AccessOwner,
    writable: bool,
    borrow: PhantomData<&'a mut T>,
}

impl<T: AccessTarget + 'static> AdaAccess<'static, T> {
    /// Move an owned wrapper into an access value. Rust still frees its target.
    pub fn owned(value: T) -> Self {
        let raw = value.access_raw();
        let access = unsafe { Self::from_raw(raw, AccessOwner::User, true) }
            .expect("an owned Ada wrapper must have a non-null target");
        forget(value);
        access
    }
}

impl<'a, T: AccessTarget> AdaAccess<'a, T> {
    /// Borrow a wrapper for a read-only call that cannot retain the target.
    ///
    /// ```compile_fail
    /// use gnatpolyglot_runtime::ada::{access::AdaAccess, arrays::PolyglotArray};
    /// let array = PolyglotArray::<i32>::new(1, 2);
    /// let access = AdaAccess::borrow(&array);
    /// drop(array);
    /// let _owner = access.owner();
    /// ```
    pub fn borrow(value: &'a T) -> Self {
        unsafe { Self::from_raw(value.access_raw(), AccessOwner::Borrowed, false) }
            .expect("a borrowed Ada wrapper must have a non-null target")
    }

    /// Borrow a wrapper for a writable call that cannot retain the target.
    pub fn borrow_mut(value: &'a mut T) -> Self {
        unsafe { Self::from_raw(value.access_raw(), AccessOwner::Borrowed, true) }
            .expect("a borrowed Ada wrapper must have a non-null target")
    }

    pub fn owner(&self) -> AccessOwner {
        self.owner
    }

    pub fn is_writable(&self) -> bool {
        self.writable
    }

    /// Relinquish Rust's ownership before passing the value to Ada. Once
    /// relinquished, the Ada library must arrange for the target to be freed.
    ///
    /// # Panics
    /// Panics unless Rust owns the target.
    pub fn into_library_owned(mut self) -> Self {
        assert_eq!(self.owner, AccessOwner::User, "Rust does not own this Ada access value");
        self.owner = AccessOwner::Library;
        self
    }

    /// Recover the original wrapper from a writable, Rust-owned access value.
    pub fn into_owned(mut self) -> Result<T, Self> {
        if self.owner != AccessOwner::User || !self.writable {
            return Err(self);
        }
        self.owner = AccessOwner::Unknown;
        Ok(unsafe { T::from_access_raw(self.raw) })
    }

    /// Use the designated object for a scope without taking ownership.
    ///
    /// # Safety
    /// The target must remain live and readable for the duration of the call.
    /// Code using the target must respect Ada and Rust aliasing requirements.
    pub unsafe fn with_ref<R>(&self, visit: impl FnOnce(&T) -> R) -> R {
        let value = ManuallyDrop::new(unsafe { T::from_access_raw(self.raw) });
        visit(&value)
    }

    /// Use the designated object mutably without taking ownership.
    ///
    /// # Safety
    /// The target must remain live and exclusively accessible for the duration
    /// of the call. The callback must leave the wrapper in place.
    ///
    /// # Panics
    /// Panics for an access-to-constant value.
    pub unsafe fn with_mut<R>(&mut self, visit: impl FnOnce(&mut T) -> R) -> R {
        assert!(self.writable, "cannot mutate an Ada access-to-constant target");
        let mut value = ManuallyDrop::new(unsafe { T::from_access_raw(self.raw) });
        visit(&mut value)
    }

    /// # Safety
    /// Non-null raw values must use this target's ABI representation. A
    /// `User` value must transfer sole ownership from the proxy.
    #[doc(hidden)]
    pub unsafe fn from_raw(raw: T::Raw, owner: AccessOwner, writable: bool) -> Option<Self> {
        if raw.address().is_null() {
            return None;
        }
        Some(Self { raw, owner, writable, borrow: PhantomData })
    }

    #[doc(hidden)]
    pub fn raw_for_call(value: Option<&Self>, minimum: AccessOwner, writable: bool) -> T::Raw {
        let Some(value) = value else {
            return T::Raw::null();
        };
        assert!(value.owner >= minimum, "Ada access value requires {minimum:?} ownership");
        assert!(!writable || value.writable, "Ada requires writable access");
        value.raw
    }

    /// Write back an Ada access parameter. An unchanged target retains the
    /// caller's ownership. A replacement has the proxy's library ownership.
    ///
    /// # Safety
    /// The raw value must be a well-formed result from the parameter's proxy.
    /// Ada must preserve the allocation if it writes back the same address.
    #[doc(hidden)]
    pub unsafe fn update_slot(slot: &mut Option<Self>, raw: T::Raw, writable: bool) {
        if let Some(previous) = slot.as_mut() {
            if previous.raw.address() == raw.address() {
                previous.raw = raw;
                return;
            }
        }
        *slot = unsafe { Self::from_raw(raw, AccessOwner::Library, writable) };
    }
}

impl<T: AccessTarget> Drop for AdaAccess<'_, T> {
    fn drop(&mut self) {
        if self.owner == AccessOwner::User {
            drop(unsafe { T::from_access_raw(self.raw) });
        }
    }
}
