//! The process that owns an install lock: whether it is still running, and its pid for messages.

// check-test-coverage: allow-untested The tests in install_lock/tests.rs exercise these units and are named for the behavior they guarantee, not for each function they touch.
use super::InstallLock;

pub(super) fn unknown_pid(lock: &InstallLock) -> String
{
    return lock
        .pid
        .map(|pid| pid.to_string())
        .unwrap_or_else(|| "unknown".to_string());
}

pub(super) fn is_lock_owner_running(lock: &InstallLock) -> bool
{
    // If the owner's creation-time fingerprint was recorded, the live PID must
    // still carry it. A mismatch means the original install process exited
    // and the OS handed its PID to an unrelated process, so the install is not
    // actually running and recovery must not be blocked on it.
    return lock
        .pid
        .is_some_and(|pid| crate::game_launch::is_program_running_as(pid, lock.pid_start));
}
