<%--
Copyright (C) 2025-2026, AdaCore
SPDX-License-Identifier: GPL-3.0-or-later
Template fragment: a single Rust struct and its impl blocks (inherent methods,
Drop, Clone, Deref/DerefMut), generated from a Proxy class.
--%>
@import com.adacore.gnatpolyglot.proxy.ClassDecl
@import com.adacore.gnatpolyglot.proxy.Module
@import com.adacore.gnatpolyglot.proxy2rust.RustAPI

@param RustAPI api
@param ClassDecl classDecl
@param Module module

!{
    var className = api.rustClassName(classDecl);
    var members = api.getMembers(classDecl);
    var regularAllocs = api.regularAllocs(members, classDecl);
    var cloneAlloc = api.findCloneAlloc(members, classDecl);
    var supportedMembers = api.supportedMethods(members);
    var mutAccessorGetters = api.mutAccessorGetters(supportedMembers);
    var fallibleClone = api.adaExceptions() && cloneAlloc != null;
    var tryCloneName = fallibleClone ? api.fallibleCloneName(supportedMembers) : "";
    var cloneArgs = "self.0.as_ptr() as *const std::ffi::c_void";
}

<%-- The opaque pointer is pub(crate) so wrappers can be built and unwrapped from other modules
     of the generated crate (cross-package type references), while staying hidden externally. --%>
#[repr(transparent)]
pub struct ${className}(pub(crate) std::ptr::NonNull<std::ffi::c_void>);

impl ${className} {
@for (int allocIdx = 0; allocIdx < regularAllocs.size(); allocIdx++)
!{
    var allocFunc = regularAllocs.get(allocIdx);
    var needsUnsafe = api.hasUnsafeParameters(allocFunc);
}
@if (needsUnsafe)
    ${api.callSafetyDoc(allocFunc, 1)}
@endif
    pub ${needsUnsafe ? "unsafe " : ""}fn ${api.rustConstructorName(allocFunc, allocIdx)}(${api.rustParameters(allocFunc)})
        ${api.returnTypeSuffix(className)} {
        ${api.unsafeBody(api.allocationExpr(className, allocFunc, api.callArguments(allocFunc)), 2)}
    }

@endfor

@for (var memberFunc : supportedMembers)
!{ var needsUnsafe = api.hasUnsafeParameters(memberFunc); }
@if (needsUnsafe)
    ${api.callSafetyDoc(memberFunc, 1)}
@endif
    pub ${needsUnsafe ? "unsafe " : ""}fn ${api.rustFunctionName(memberFunc)}${api.callbacks().generics(memberFunc)}(${api.methodSignatureParams(memberFunc)})
        ${api.rustReturnTypeSuffix(memberFunc)}${api.callbacks().bounds(memberFunc, 1)} {
        ${api.unsafeBody(api.memberFfiCallExpr(memberFunc), 2)}
    }

@endfor

@for (var getter : mutAccessorGetters)
    pub fn ${api.rustMutAccessorName(getter)}(&mut self)${api.mutAccessorReturnTypeSuffix(getter)} {
        unsafe { ${api.mutAccessorExpr(getter)} }
    }

@endfor
@if (fallibleClone)
    /// Copy this value through the Ada proxy, reporting any captured exception.
    pub fn ${tryCloneName}(&self)${api.returnTypeSuffix(className)} {
        unsafe { ${api.allocationExpr(className, cloneAlloc, cloneArgs)} }
    }

@endif
}

@if (api.isAccessTarget(classDecl))
unsafe impl gnatpolyglot_runtime::ada::access::AccessTarget for ${className} {
    type Raw = *mut ::std::ffi::c_void;

    fn access_raw(&self) -> Self::Raw {
        self.0.as_ptr()
    }

    unsafe fn from_access_raw(raw: Self::Raw) -> Self {
        Self(::std::ptr::NonNull::new(raw).expect("null Ada record address"))
    }
}

@endif
@if (members.freeFunction != null)
impl Drop for ${className} {
    fn drop(&mut self) {
        unsafe { ffi::${members.freeFunction.symbol}(self.0.as_ptr() as *mut std::ffi::c_void) }
    }
}

@endif

@if (cloneAlloc != null)
impl Clone for ${className} {
    fn clone(&self) -> ${className} {
    @if (fallibleClone)
        self.${tryCloneName}().unwrap_or_else(|error| panic!("{error}"))
    @else
        unsafe { ${api.allocationExpr(className, cloneAlloc, cloneArgs)} }
    @endif
    }
}

@endif

@if (api.hasParent(classDecl))
!{ var parentPath = api.rustParentTypePath(classDecl, module); }
impl std::ops::Deref for ${className} {
    type Target = ${parentPath};
    fn deref(&self) -> &${parentPath} {
        unsafe { &*(self as *const ${className} as *const ${parentPath}) }
    }
}

impl std::ops::DerefMut for ${className} {
    fn deref_mut(&mut self) -> &mut ${parentPath} {
        unsafe { &mut *(self as *mut ${className} as *mut ${parentPath}) }
    }
}

@endif
