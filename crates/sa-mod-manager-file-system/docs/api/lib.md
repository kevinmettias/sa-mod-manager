## Summary

Atomic file-system primitives extracted for reuse by XVPE.

Every write goes through a sibling staging file, is fsynced, then replaces
the destination atomically. A crash leaves either the old file or the new
one, never a truncated control file or a half-copied save.
