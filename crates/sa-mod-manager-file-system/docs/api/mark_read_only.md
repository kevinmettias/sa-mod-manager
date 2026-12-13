## Summary

Mark an existing file read-only again.

## Contract

A player or a tool marks a config read-only to keep its settings; the
manager clears the attribute to replace the file and gives it back when it
restores the original. A file that is read-only already is left as it is.

## Errors

Returns the I/O error from reading the file's metadata or setting the
attribute; a missing file is an error.
