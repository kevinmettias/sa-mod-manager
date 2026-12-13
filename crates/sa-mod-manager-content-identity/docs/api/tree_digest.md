## Summary

The canonical digest over a set of file entries, sorted by path.

## Contract

Callers that already have per-file hashes reuse this instead of re-reading a
tree.
