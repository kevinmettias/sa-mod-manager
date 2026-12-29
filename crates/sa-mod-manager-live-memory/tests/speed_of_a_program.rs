//! The speed of a program that really runs is changed: that of this test. It is a file of its own,
//! because time goes wrong for everything else in it.

#![cfg(windows)]

use sa_mod_manager_live_memory::space::{Module, Space};
use sa_mod_manager_live_memory::speed::{set_factor, take_clocks};
use sa_mod_manager_live_memory::system::{Access, RunningProgram};
use std::time::{Duration, Instant};

/// How long a wait of the system seems to be. The best of a few, as another program can hold this one up.
fn seems_to_take(real: Duration) -> f64
{
    let once = || {
        let begun = Instant::now();
        std::thread::sleep(real);
        return begun.elapsed().as_secs_f64();
    };
    return (0..5).map(|_| return once()).fold(f64::INFINITY, f64::min);
}

#[test]
fn time_goes_as_fast_as_it_is_told()
{
    let program = RunningProgram::open(std::process::id(), Access::Change).expect("this program");
    let own: Vec<Module> = program.modules().iter().take(1).cloned().collect();
    let before = Instant::now();
    let taken = take_clocks(&program, &own).expect("the clocks of this program");
    assert!(before.elapsed() < Duration::from_secs(60), "the clock did not jump when it was taken over");

    let wait = Duration::from_millis(50);
    let usual = seems_to_take(wait);
    assert!((0.045..0.5).contains(&usual), "as before: {usual}");
    set_factor(&program, &taken, 20.0).expect("in reach");
    let fast = seems_to_take(wait);
    assert!((0.9..10.0).contains(&fast), "twenty times as fast: {fast}");
    set_factor(&program, &taken, 0.1).expect("in reach");
    let slow = seems_to_take(wait);
    assert!((0.0045..0.045).contains(&slow), "a tenth as fast: {slow}");

    // Many threads ask at once, and for none of them the time goes back.
    set_factor(&program, &taken, 3.0).expect("in reach");
    let threads: Vec<_> = (0..8).map(|_| {
        return std::thread::spawn(|| {
            let mut last = Instant::now();
            for _ in 0..20_000
            {
                let now = Instant::now();
                assert!(now >= last);
                last = now;
            }
        });
    }).collect();
    for thread in threads
    {
        thread.join().expect("time went on for each");
    }
}
