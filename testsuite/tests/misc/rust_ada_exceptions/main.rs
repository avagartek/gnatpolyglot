use exception_probe::ada::exceptions::{AdaException, AdaExceptionKind};
use exception_probe::probe::{self, Item, State};
use std::ffi::c_int;

extern "C" {
    fn probe_value(code: c_int) -> c_int;
    fn probe_has_pending() -> c_int;
}

fn report(error: &dyn std::error::Error) -> String {
    error.to_string()
}

fn main() -> Result<(), AdaException> {
    assert_eq!(probe::value(0)?, 42);
    probe::run(0)?;
    assert!(probe::invert(false)?);
    assert!(!probe::invert(true)?);
    assert_eq!(probe::state(0)?, State::Ready);
    assert_eq!(
        probe::state(1).unwrap_err().kind(),
        AdaExceptionKind::ConstraintError
    );

    for (code, kind, name) in [
        (1, AdaExceptionKind::ConstraintError, "CONSTRAINT_ERROR"),
        (2, AdaExceptionKind::ProgramError, "PROGRAM_ERROR"),
        (3, AdaExceptionKind::StorageError, "STORAGE_ERROR"),
        (4, AdaExceptionKind::TaskingError, "TASKING_ERROR"),
    ] {
        let error = probe::run(code).unwrap_err();
        assert_eq!(error.id(), code - 5);
        assert_eq!(error.kind(), kind);
        assert_eq!(error.name(), Some(name));
        assert_eq!(unsafe { probe_has_pending() }, 0);
    }
    assert_eq!(
        report(&probe::value(1).unwrap_err()),
        "CONSTRAINT_ERROR: out of range"
    );

    let declared = probe::value(5).unwrap_err();
    assert_eq!(declared.kind(), AdaExceptionKind::Declared("PROBE.BAD_INPUT"));
    assert_eq!(declared.name(), Some("PROBE.BAD_INPUT"));
    assert_eq!(declared.id(), 7);
    let unknown = probe::value(6).unwrap_err();
    assert_eq!(unknown.id(), 0);
    assert_eq!(unknown.kind(), AdaExceptionKind::Unknown);
    assert_eq!(unknown.name(), None);
    assert_eq!(unknown.message(), "byte �");

    // A failed unchecked call must not contaminate the next checked call.
    assert_eq!(unsafe { probe_value(1) }, 0);
    assert_eq!(unsafe { probe_has_pending() }, 1);
    std::thread::spawn(|| {
        assert_eq!(unsafe { probe_has_pending() }, 0);
        assert_eq!(probe::value(5).unwrap_err().message(), "bad input");
    })
    .join()
    .unwrap();
    assert_eq!(unsafe { probe_has_pending() }, 1);
    assert_eq!(probe::value(0)?, 42);
    assert_eq!(unsafe { probe_has_pending() }, 0);
    assert_eq!(declared.message(), "bad input");

    assert_eq!(
        Item::new(-1).err().unwrap().kind(),
        AdaExceptionKind::Declared("PROBE.BAD_INPUT")
    );
    let mut item = Item::new(10)?;
    assert_eq!(item.try_clone()?.get_value()?, 10);
    assert_eq!(item.clone().get_value()?, 10);
    *item.get_value_mut()? = -1;
    assert_eq!(item.get_value().unwrap_err().message(), "invalid item");
    assert_eq!(item.get_value_mut().unwrap_err().message(), "invalid item");
    assert_eq!(item.try_clone().err().unwrap().message(), "negative value");
    println!("Ada exception mapping passed");
    Ok(())
}
