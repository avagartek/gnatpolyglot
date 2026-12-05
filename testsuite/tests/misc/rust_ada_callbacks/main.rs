use callback_probe::ada::arrays::PolyglotArray;
use callback_probe::ada::exceptions::{AdaException, AdaExceptionKind};
use callback_probe::ada::strings::{PolyglotStr, PolyglotString};
use callback_probe::probe::{self, Choice};
use std::panic;

fn main() -> Result<(), AdaException> {
    let mut calls = 0;
    let value = unsafe {
        probe::twice(
            |i| {
                calls += 1;
                i + calls
            },
            10,
        )?
    };
    assert_eq!((value, calls), (13, 2));
    assert_eq!(
        unsafe { probe::combine(|i: i32| i + 4, |i: i32| i * 2, 5)? },
        18
    );
    let write_output = |output: &mut std::mem::MaybeUninit<i32>| {
        output.write(42);
    };
    assert_eq!(unsafe { probe::from_output(write_output)? }, 42);
    assert!(unsafe {
        probe::check(|flag, choice| flag && choice == Choice::Ready, true, Choice::Ready)?
    });
    assert!(!unsafe { probe::check(|flag, _| flag, false, Choice::Idle)? });
    assert_eq!(
        unsafe { probe::with_item(|item: &probe::Item| item.get_value(), 29)? },
        29
    );
    let nested = |item: &probe::Item| unsafe { item.apply(|i| i + 6) };
    assert_eq!(unsafe { probe::with_item(nested, 9)? }, 15);
    assert_eq!(probe::free_count(), 0);
    let mut array = PolyglotArray::new(4, 6);
    array.set(5, 30_i32);
    assert_eq!(unsafe { probe::with_array(|a: &PolyglotArray<i32>| a.get(5).unwrap(), &array)? }, 30);
    assert_eq!(array.get(5), Some(30));
    let text = PolyglotString::from("Ada");
    let text_len = |data: &PolyglotStr| data.to_string().len() as i32;
    assert_eq!(unsafe { probe::with_text(text_len, &text)? }, 3);

    let result = unsafe {
        probe::catch_program_error(|_| Err(AdaException::program_error("intentional failure")))?
    };
    assert_eq!(result, 99);
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let error = unsafe { probe::twice(|_| -> i32 { panic!("deliberate panic") }, 0) }.unwrap_err();
    panic::set_hook(hook);
    assert_eq!(error.kind(), AdaExceptionKind::ProgramError);
    assert!(error.message().contains("deliberate panic"));

    let caught = unsafe { probe::catch_known_error(|_| probe::fail_known(|_| 0, 0))? };
    assert_eq!(caught, 66);
    let empty = unsafe { probe::fail_known(|_| 0, 1) }.unwrap_err();
    assert_eq!(empty.message(), "");
    let caught_empty = unsafe { probe::catch_known_error(|_| probe::fail_known(|_| 0, 1))? };
    assert_eq!(caught_empty, 67);
    let round_trip = unsafe { probe::twice(|_| probe::fail_known(|_| 0, 0), 1) }.unwrap_err();
    assert_eq!(round_trip.kind(), AdaExceptionKind::Declared("PROBE.KNOWN_ERROR"));
    assert_eq!(round_trip.message(), "named callback error");

    let restored = unsafe { probe::catch_hidden_error(|_| probe::fail_hidden(|_| 0))? };
    assert_eq!(restored, 71);

    let hidden = unsafe { probe::fail_hidden(|_| 0) }.unwrap_err();
    assert_eq!(hidden.kind(), AdaExceptionKind::Unknown);
    assert_eq!(hidden.message(), "before");
    let shared = hidden.clone();
    assert_eq!(hidden, shared);
    // Ada consumes a fresh copy even when the same Rust error is forwarded again.
    let worker = std::thread::spawn(move || unsafe {
        probe::catch_hidden_error(|_| Err(shared.clone()))
    });
    assert_eq!(worker.join().unwrap()?, 71);
    assert_eq!(unsafe { probe::catch_hidden_error(|_| Err(hidden.clone()))? }, 71);
    std::thread::spawn(move || drop(hidden)).join().unwrap();

    assert_eq!(unsafe { probe::twice(|i| i + 1, 0)? }, 2);

    println!("Ada/Rust callbacks passed");
    Ok(())
}
