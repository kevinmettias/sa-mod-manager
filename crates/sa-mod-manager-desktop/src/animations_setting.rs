//! Whether Windows is set to show animations. Some people get dizzy from them and switch
//! them off for all programs, and this one is no exception.

use std::sync::OnceLock;

/// Asked once: who changes it sees that at the next start.
pub(crate) fn are_wanted() -> bool
{
    static WANTED: OnceLock<bool> = OnceLock::new();
    return *WANTED.get_or_init(|| return asked().unwrap_or(true));
}

/// `None` where nobody can tell.
#[cfg(windows)]
fn asked() -> Option<bool>
{
    const GET_ANIMATIONS: u32 = 0x1042;

    #[link(name = "user32")]
    unsafe extern "system"
    {
        fn SystemParametersInfoW(action: u32, parameter: u32, answer: *mut i32, notify: u32) -> i32;
    }

    let mut answer = 1i32;
    // SAFETY: this question writes one BOOL to the place that it is given, which lives until
    // the call is over.
    let is_told = unsafe { SystemParametersInfoW(GET_ANIMATIONS, 0, &mut answer, 0) } != 0;
    return is_told.then_some(answer != 0);
}

#[cfg(not(windows))]
fn asked() -> Option<bool>
{
    return None;
}

#[cfg(all(test, windows))]
mod tests
{
    #[test]
    fn windows_answers()
    {
        assert!(super::asked().is_some());
    }
}
