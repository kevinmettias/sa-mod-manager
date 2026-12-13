## Summary

External-tool invocation primitives extracted for reuse by XVPE.

A [`Tool`] describes one program invocation: arguments, environment and
whether stderr is captured or discarded. Its stdout and stderr are piped so
callers can stream a tool's output under their own byte budget. On Windows
the child is started without a console window, so a GUI manager can run
7-Zip-style tools without flashing a terminal.
