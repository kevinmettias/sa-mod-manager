## Summary

Byte-level form of [`write_text_atomic`] for content that is not UTF-8.

## Contract

Legacy Windows code-page configs and presets are written back in the
encoding they were read in.

## Errors

Returns the I/O error from the staging write or the atomic replace.
