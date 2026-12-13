## Summary

A typed, durable journal record extracted for reuse by XVPE.

A journal is one JSON record written atomically as a whole. Callers decide
the record type and label; recovery only ever sees a complete state before
or after a change. The size cap is supplied by the caller so a corrupt or
oversized control file fails cleanly instead of being read whole.
