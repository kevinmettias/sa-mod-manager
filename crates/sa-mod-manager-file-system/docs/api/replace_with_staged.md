## Summary

Move a caller's fully written, synchronized staging file over
`destination`, retrying the transient refusals a scanner or indexer holding
the destination produces.

## Contract

For a caller that streams its own staging file (hashing while it copies),
the staging file is the caller's to remove when this fails.

## Errors

Returns the I/O error from the atomic replace after the retries are spent.
