## Summary

Read the record, or `None` when the journal does not exist yet.

## Errors

Returns [`JournalError::Io`] when the file cannot be read, and
[`JournalError::Invalid`] when it is above the size cap or is not the
record type.
