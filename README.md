## jvm-attach

A Rust library for attaching to a running JVM and issuing dynamic commands (thread dumps, heap dumps, agent loading, `jcmd`, and friends).

It's built to be used **as a library, not a CLI**. Rather than having you assemble and send raw command strings,
commands are modeled as a typed `Command` enum, so the set of operations and their arguments are expressed and
checked in Rust instead of stringly-typed at the call site.

Much of the implementation is a direct port of [jattach](https://github.com/apangin/jattach), adapted to Rust.

### Status

This is an early, unfinished version. The HotSpot attach mechanism is implemented for Windows and POSIX;
the **OpenJ9 mechanism is not yet implemented**. Expect gaps and possibly breaking changes.
