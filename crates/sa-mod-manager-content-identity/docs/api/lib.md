## Summary

Content identity primitives extracted for reuse by XVPE.

These functions only depend on `sha2`, serde and `std`: they hash files and
in-memory values and produce a deterministic tree digest. The application's
security checks (reparse-point rejection, which files count) stay in the
caller, so the same identity rules can be used against any tree.
