//! What `system` has on Windows, for a computer that is not one: no program can be opened there, and
//! whoever asks is told so. The crates above are the same everywhere for it.

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::Width;

const NOT_HERE: &str = "the memory of a running program can only be looked at on Windows";

/// What a program is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access
{
    Read,
    Change,
}

/// There is none.
#[derive(Debug)]
pub enum RunningProgram {}

impl RunningProgram
{
    /// # Errors
    /// Always.
    pub fn open(_process_id: u32, _access: Access) -> Result<Self, String>
    {
        return Err(NOT_HERE.to_string());
    }

    #[must_use]
    pub fn process_id(&self) -> u32
    {
        match *self {}
    }

    pub fn refresh_modules(&mut self)
    {
        match *self {}
    }
}

impl Space for RunningProgram
{
    fn width(&self) -> Width
    {
        match *self {}
    }

    fn modules(&self) -> &[Module]
    {
        match *self {}
    }

    fn regions(&self) -> Vec<Region>
    {
        match *self {}
    }

    fn read(&self, _at: u64, _into: &mut [u8]) -> bool
    {
        match *self {}
    }

    fn write(&self, _at: u64, _bytes: &[u8]) -> Result<(), String>
    {
        match *self {}
    }

    fn reserve(&self, _near: Option<u64>, _size: usize) -> Result<u64, String>
    {
        match *self {}
    }

    fn release(&self, _at: u64) -> Result<(), String>
    {
        match *self {}
    }
}

pub mod watch
{
    use super::RunningProgram;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Use
    {
        Write,
        Access,
        Run,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Hit
    {
        pub at: u64,
        pub place: String,
        pub text: String,
        pub count: u64,
        pub registers: Vec<(String, u64)>,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct WatchOptions
    {
        pub place: u64,
        pub length: u32,
        pub purpose: Use,
        pub most_time: Duration,
    }

    /// # Errors
    /// Never: there is no program that it could be called for.
    pub fn watch(program: &RunningProgram, _options: &WatchOptions, _is_stopped: &AtomicBool, _is_enough: &dyn Fn(&[Hit]) -> bool) -> Result<Vec<Hit>, String>
    {
        match *program {}
    }
}

pub mod used_places
{
    use super::RunningProgram;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct UsedPlace
    {
        pub at: u64,
        pub count: u64,
        pub value: String,
        pub begins: Option<u64>,
        pub registers: Vec<(String, u64)>,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct UsedPlaces
    {
        pub instruction: String,
        pub offset: Option<u64>,
        pub places: Vec<UsedPlace>,
    }

    /// # Errors
    /// Never: there is no program that it could be called for.
    pub fn used_places(program: &RunningProgram, _at: u64, _most_time: Duration, _is_stopped: &AtomicBool, _is_enough: &dyn Fn(usize) -> bool) -> Result<UsedPlaces, String>
    {
        match *program {}
    }
}

pub mod trace
{
    use super::RunningProgram;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    pub struct TraceOptions<'a>
    {
        pub place: u64,
        pub most_steps: usize,
        pub goes_into_calls: bool,
        pub most_time: Duration,
        pub is_of_game: &'a dyn Fn(u64) -> bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Step
    {
        pub at: u64,
        pub place: String,
        pub text: String,
        pub depth: usize,
        pub registers: Vec<(&'static str, u64)>,
    }

    impl Step
    {
        #[must_use]
        pub fn news_since(&self, _before: Option<&Self>) -> String
        {
            return String::new();
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum End
    {
        NeverThere,
        Returned,
        Enough,
        Stopped,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Trace
    {
        pub steps: Vec<Step>,
        pub end: End,
    }

    /// # Errors
    /// Never: there is no program that it could be called for.
    pub fn trace(program: &RunningProgram, _options: &TraceOptions<'_>, _is_stopped: &AtomicBool) -> Result<Trace, String>
    {
        match *program {}
    }
}

pub mod pause
{
    use super::RunningProgram;
    use std::marker::PhantomData;

    #[must_use]
    pub fn is_paused(program: &RunningProgram) -> bool
    {
        match *program {}
    }

    /// # Errors
    /// Never: there is no program that it could be called for.
    pub fn pause(program: &RunningProgram) -> Result<(), String>
    {
        match *program {}
    }

    pub fn resume(program: &RunningProgram) -> bool
    {
        match *program {}
    }

    pub struct StandStill<'program>(PhantomData<&'program RunningProgram>);

    impl<'program> StandStill<'program>
    {
        /// # Errors
        /// Never: there is no program that it could be called for.
        pub fn of(program: &'program RunningProgram) -> Result<Self, String>
        {
            match *program {}
        }
    }
}

/// The keyboard is not asked here, as there is no game to play.
pub mod keys
{
    use crate::hotkey::Hotkey;

    #[must_use]
    pub fn is_down(_key: Hotkey) -> bool
    {
        return false;
    }

    #[must_use]
    pub fn is_in_front(_process_id: u32) -> bool
    {
        return false;
    }

    pub fn sound(_is_on: bool) {}
}
