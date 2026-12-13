## Summary

Write the whole record atomically, with a trailing newline.

## Errors

Returns [`JournalError::Serialize`] when the record cannot be encoded,
and [`JournalError::Io`] when the file cannot be written.
