# lsm-embedded


[![License: MIT/Apache-2.0](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE)

**Write-optimised LSM storage for WASM and embedded devices.**

[Features](#features) •
[Quick Start](#quick-start) •
[Documentation](#documentation) •
[Benchmarks](#benchmarks) •
[Contributing](#contributing)

---

## The Problem

Edge devices need fast write-optimised storage, but existing solutions don't fit:

- **SQLite** → Slow writes on flash, B-tree fragmentation
- **RocksDB** → Won't compile to WASM, 100MB+ memory
- **LMDB** → Memory-maps the entire database
- **Sled** → No `no_std` support, no WASM

**Our solution:** A lightweight LSM-tree storage engine designed specifically for constrained environments.

---

## Features

-  **`no_std` + `alloc` support** — Works on embedded devices that provide a heap allocator
-  **WASM support** — Compiles to WebAssembly for edge computing
-  **Bounded memtable** — Entry count and value arena are fixed up front; flushing and compaction allocate
-  **Write-optimised** — Tiered compaction for high ingestion rates
-  **Crash-safe** — Write-ahead log and a double-buffered manifest, both checksummed
-  **Updates and deletes** — Overwrites and tombstones; the newest value wins
-  **Benchmarks** — Run `cargo bench`; no figures are published yet
-  **Flexible storage** — Works with files, SPI flash, or in-memory
-  **Rust safe code** — `#![forbid(unsafe_code)]`

---

## Quick Start

Add to your `Cargo.toml`:

```toml
[dependencies]
lsm-embedded = "0.1.0"