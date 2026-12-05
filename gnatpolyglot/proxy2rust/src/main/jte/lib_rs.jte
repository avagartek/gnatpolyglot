<%--
Copyright (C) 2025-2026, AdaCore
SPDX-License-Identifier: GPL-3.0-or-later
Template file to generate the root lib.rs for a Rust binding crate.
--%>
@import com.adacore.gnatpolyglot.proxy.Proxy
@import com.adacore.gnatpolyglot.proxy2rust.RustAPI

@param RustAPI api
@param Proxy proxy
@param boolean hasRecordArrays
@param boolean embedded

!{
    var userModules = proxy.modules.stream()
            .filter(m -> !api.isGnatpolyglotModule(m))
            .toList();
    var hasCallbacks = api.hasBoundCallbacks(userModules);
}

@if (embedded)
#![no_std]
@else
// Re-export the runtime support module tree (ada::arrays, ada::strings, ...) so downstream code
// can name those types through this crate without taking a direct dependency on the runtime
// crate. The module path is preserved (not flattened), mirroring the C++ gnatpolyglot::ada::*
// namespaces: a `use <crate>::ada::arrays::PolyglotArray;` then needs no further mention of Ada.
pub use gnatpolyglot_runtime::ada;
@endif
@if (api.adaExceptions() || hasCallbacks)

// Match the IDs emitted by the Ada2Proxy exception handler for this proxy.
#[allow(dead_code)]
const __GNATPOLYGLOT_ADA_EXCEPTIONS: &[(::std::ffi::c_int, &str)] = &[
@for (var exception : api.exceptionDeclarations(userModules))
    (${exception.enumValue}, "${api.adaExceptionName(exception)}"),
@endfor
];
@endif

@if (hasCallbacks)
!{ var factories = api.exceptionFactories(userModules); }
@if (!factories.isEmpty())
extern "C" {
@for (int i = 0; i < factories.size(); i++)
!{ var factory = factories.get(i); }
    #[link_name = "${factory.create()}"]
    fn __gnatpolyglot_exception_${i}() -> *mut ::std::ffi::c_void;
    #[link_name = "${factory.createWithMessage()}"]
    fn __gnatpolyglot_exception_message_${i}(message: ada::arrays::ArrayData)
        -> *mut ::std::ffi::c_void;
@endfor
}
@endif
const __GNATPOLYGLOT_EXCEPTION_FACTORIES: &[ada::exceptions::ExceptionFactory] = &[
@for (int i = 0; i < factories.size(); i++)
!{ var exception = factories.get(i).declaration(); }
    ada::exceptions::ExceptionFactory {
        id: ${exception.enumValue},
        name: "${api.adaExceptionName(exception)}",
        create: __gnatpolyglot_exception_${i},
        create_with_message: __gnatpolyglot_exception_message_${i},
    },
@endfor
];
@endif

@for (var module : userModules)
pub mod ${api.rustModuleName(module)};
@endfor
@if (hasRecordArrays)
// PolyglotArrayElement impls for record element types (see arrays.rs).
mod arrays;
@endif
