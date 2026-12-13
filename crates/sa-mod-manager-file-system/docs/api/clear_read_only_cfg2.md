## Summary

Clear the read-only attribute of an existing file so it can be replaced or
Clear the read-only attribute so the manager can replace or remove a file.

## Contract

Windows refuses both on a read-only file, and a player or a tool marks a
config read-only to keep its settings. A missing file, or one that is
writable already, is left as it is.

## Errors

Returns the I/O error from clearing the attribute.
