## Summary

Copy `source` over `destination` through a sibling staging file, fsync, then
an atomic replace.

## Contract

A user file is never left truncated if the process or the machine dies
mid-copy.

## Errors

Returns the I/O error from reading the source, writing the staging file, or
the atomic replace.
