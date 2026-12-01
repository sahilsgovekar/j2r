# Milestone 14 remote baseline verification

Milestone 14 is DONE. The complete existing baseline passed on a fresh GitHub-hosted Linux runner on 2026-12-01.

| Evidence | Recorded value |
| --- | --- |
| Repository | sahilsgovekar/j2r |
| Workflow | Prototype CI |
| Run | [46678548833](https://github.com/sahilsgovekar/j2r/actions/runs/46678548833) |
| Job | [prototype](https://github.com/sahilsgovekar/j2r/actions/runs/46678548833/job/142753143306) |
| Tested commit | f1ed65c3df13ec9955937967c24651eeceaf940f |
| Result | Completed successfully, with all test steps passing |
| Job started | 2026-12-01 15:23:50 UTC |
| Job completed | 2026-12-01 15:30:25 UTC |
| Runner | GitHub-hosted ubuntu-24.04, x86_64-unknown-linux-gnu |
| Operating system | Ubuntu 24.04.5 LTS |
| Runner image | 20261122.23.1 |
| Java | Eclipse Temurin 21.0.13+2 |
| Rust | 1.96.0, selected by rust-toolchain.toml |

## Executed checks

| Check | Result |
| --- | --- |
| Compiler rustfmt | Passed |
| Compiler Rust tests | 14 passed |
| Maven frontend package and JUnit | Build succeeded, 7 passed |
| Calculator differential suite | Passed, including overflow and unsupported arithmetic |
| HelloWorld differential suite | Passed, including changed console output and unsupported overloads |
| Static-call suite | Passed, including 16 differential input pairs, overloads and recursion rejection |
| Multi-file suite | Passed, including 16 input pairs, qualified routes, cycle and dependency checks |
| Spring classpath suite | Passed, including ordered Maven parity and runtime-only binding rejection |
| HTTP runtime rustfmt | Passed |
| Locked runtime Cargo dependency fetch | Passed |
| Offline locked HTTP runtime tests | 6 passed |
| First Spring HTTP suite | 14 HTTP comparisons passed |
| Constructor injection and record suite | 15 HTTP comparisons passed |
| JSON request and multiple-route suite | 51 HTTP comparisons passed |
| Jakarta validation suite | 58 HTTP comparisons passed |
| String and nullable DTO suite | 52 HTTP comparisons passed |

The five Python suites executed 190 HTTP comparisons against the Java reference applications. Their unsupported-source checks also passed.

## Dependency setup and reproducibility

The Java setup log reported a Maven cache miss. The frontend Maven package populated its own dependencies, the Spring classpath suite populated the web graph, and the validation suite populated the web-plus-validation graph through their documented pinned Maven dependency-plugin commands. Both ordered JAR graphs and SHA-256 records were verified against Maven. The workflow fetched the pinned Rust HTTP dependencies before its offline runtime/native build checks.

The first run also installed the pinned Rust toolchain successfully. Its logs identified deprecated implicit rustup installation and Java setup v4. The milestone update moves checkout and Java setup to v5 for Node 24 support and explicitly installs Rust 1.96.0 with rustfmt. Manual workflow dispatch is available for repeat verification.

The workflow definition and the verification commands provide the repeatable baseline. Broader version/platform matrices and release qualification are tracked by later milestones.

[Workflow definition](../../.github/workflows/ci.yml) · [Verification commands](../../AGENT.md#verification-commands) · [Milestone roadmap](../../milestone.md)
