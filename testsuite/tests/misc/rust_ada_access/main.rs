use access_probe::ada::access::{AccessOwner, AdaAccess};
use access_probe::ada::arrays::PolyglotArray;
use access_probe::ada::exceptions::{AdaException, AdaExceptionKind};
use access_probe::ada::strings::PolyglotString;
use access_probe::probe::{self, Item};
use std::panic;

fn rejects(call: impl FnOnce()) {
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let result = panic::catch_unwind(panic::AssertUnwindSafe(call));
    panic::set_hook(hook);
    assert!(result.is_err());
}

fn main() -> Result<(), AdaException> {
    assert_eq!(unsafe { probe::read(None)? }, -1);
    assert!(probe::retained()?.is_none());
    let mut item = Item::new(12)?;
    {
        let borrowed = AdaAccess::borrow_mut(&mut item);
        assert_eq!(borrowed.owner(), AccessOwner::Borrowed);
        unsafe { probe::write(&borrowed, 13)? };
        rejects(|| unsafe { probe::retain(Some(&borrowed)).unwrap() });
    }
    assert_eq!(item.get_value()?, 13);

    let constant = probe::constant_item()?;
    assert_eq!(constant.owner(), AccessOwner::Static);
    assert!(!constant.is_writable());
    assert_eq!(unsafe { probe::read(Some(&constant))? }, 83);
    rejects(|| unsafe { probe::write(&constant, 22).unwrap() });
    assert!(constant.into_owned().is_err());

    let before = probe::release_count()?;
    let owned = probe::new_access(20)?.unwrap();
    assert_eq!(owned.owner(), AccessOwner::User);
    let item_from_access = owned.into_owned().ok().unwrap();
    assert_eq!(item_from_access.get_value()?, 20);
    drop(item_from_access);
    assert_eq!(probe::release_count()?, before + 1);

    let retained = AdaAccess::owned(Item::new(31)?).into_library_owned();
    unsafe { probe::retain(Some(&retained))? };
    drop(retained);
    let other = probe::retained()?.unwrap();
    assert_eq!(other.owner(), AccessOwner::Library);
    assert_eq!(unsafe { other.with_ref(Item::get_value)? }, 31);
    drop(other);
    assert_eq!(probe::release_count()?, before + 1);
    probe::release()?;
    assert_eq!(probe::release_count()?, before + 2);
    assert!(probe::retained()?.is_none());

    let mut slot = probe::new_access(40)?;
    unsafe { probe::update(&mut slot, 2)? };
    assert_eq!(slot.as_ref().unwrap().owner(), AccessOwner::User);
    let error = unsafe { probe::update(&mut slot, 3) }.unwrap_err();
    assert_eq!(error.kind(), AdaExceptionKind::ConstraintError);
    assert_eq!(unsafe { probe::read(slot.as_ref())? }, 40);
    unsafe { probe::update(&mut slot, 1)? };
    assert_eq!(probe::release_count()?, before + 3);
    assert_eq!(slot.as_ref().unwrap().owner(), AccessOwner::Library);
    unsafe { slot.as_mut().unwrap().with_mut(|v| v.get_value_mut().map(|x| *x = 50))? };
    assert_eq!(unsafe { probe::read(slot.as_ref())? }, 50);
    unsafe { probe::update(&mut slot, 0)? };
    assert!(slot.is_none());
    assert_eq!(probe::release_count()?, before + 3);

    assert!(unsafe { probe::array_echo(None)? }.is_none());
    let mut array = PolyglotArray::<i32>::new(4, 6);
    array.set(5, 91);
    let mut array_slot = Some(AdaAccess::borrow_mut(&mut array));
    let view = unsafe { probe::array_echo(array_slot.as_ref())? }.unwrap();
    assert_eq!(unsafe { view.with_ref(|a| (a.begin(), a.end(), a.get(5))) }, (4, 6, Some(91)));
    drop(view);
    unsafe { probe::clear_array(&mut array_slot)? };
    assert!(array_slot.is_none());
    drop(array_slot);
    assert_eq!(array.get(5), Some(91));

    let text = PolyglotString::from("access text");
    let borrowed = AdaAccess::borrow(&text);
    let view = unsafe { probe::string_echo(Some(&borrowed))? }.unwrap();
    assert_eq!(unsafe { view.with_ref(ToString::to_string) }, "access text");

    // The Ada getter returns a library-owned handle. Setters and constructors
    // that retain access components require a handoff even with older proxy IR.
    let temporary = AdaAccess::borrow_mut(&mut item);
    let mut container = Item::new(0)?;
    rejects(|| unsafe { container.set_link(Some(&temporary)).unwrap() });
    rejects(|| unsafe { drop(Item::new_1(Some(&temporary)).ok().unwrap()) });
    let member = AdaAccess::owned(Item::new(76)?).into_library_owned();
    let mut linked = unsafe { Item::new_1(Some(&member))? };
    {
        let link = linked.get_link()?.unwrap();
        assert_eq!(link.owner(), AccessOwner::Library);
        assert_eq!(unsafe { link.with_ref(Item::get_value)? }, 76);
    }
    linked.release_link()?;
    assert!(linked.get_link()?.is_none());

    println!("Ada access mapping passed");
    Ok(())
}
