# Contributing

Use the checked-in fixture and differential harness before extending the profile. For each new construct, add a binding-aware frontend test, a validator test and differential cases covering Java edge behavior. Update COMPATIBILITY.md and record the rationale and verification in buildLog.md. When changing the wire schema, keep released field numbers stable and update version handling deliberately.
