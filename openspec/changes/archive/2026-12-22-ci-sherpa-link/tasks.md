## 1. Linux Rust cache

- [x] 1.1 Refresh Sherpa build metadata and handle missing static C API archives.
- [x] 1.2 Check cold, complete and incomplete cache fixtures and compare workflow commands.
- [x] 1.3 Confirm linking in CI on a restored cache. Confirmed by master CI run 51104312796 (`25323c7ef`): the Rust cache was restored with a full match and the Rust job passed.
