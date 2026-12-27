# Support FAQ and troubleshooting

This guide collects common questions and first checks for smid. It complements the README, CONTRIBUTING.md, SECURITY.md, and the documentation in `docs` and `documentation`.

## Getting support

Search existing issues before opening a new one. Include the crate or command involved, Rust toolchain version, operating system, GPU model and driver where relevant, the pinned model and workload identifiers, and the exact error text. For measurement problems, state the bundle identifier, comparison baseline, and quality metric used.

Remove API keys, private model paths, proprietary prompts, and customer data from logs. For security concerns, follow SECURITY.md.

## FAQ

### What is a `.smid` bundle?

A `.smid` bundle is an immutable compiled artefact for one fixed LLM deployment, including the pinned model, workload, and GPU assumptions described in the README.

### Why compare against tuned vLLM?

The comparison is intended to measure the compiled deployment against a tuned vLLM baseline at matched output quality, so speed claims are tied to a quality check.

### Which Rust toolchain should I use?

Use the toolchain pinned in `rust-toolchain.toml`. Include `rustc --version` and `cargo --version` in bug reports.

### Where do crates, tests, and operations material live?

Crates live in `crates`, tests in `tests`, scripts in `scripts`, and operations material in `ops`. Follow nearby examples and CONTRIBUTING.md when adding code or documentation.

## Troubleshooting

### Cargo build fails

Confirm the pinned toolchain is active, run the failing command from the repository root, and read the first compiler error. Check whether the failure also happens on a clean checkout before changing `Cargo.lock`.

### GPU is not detected or runs out of memory

Record the GPU model, driver version, CUDA version where relevant, model size, batch settings, and peak memory. Try a smaller workload to separate capacity limits from configuration errors.

### Bundle creation fails

Check that the model, workload, and GPU configuration are pinned and readable, and that output paths are writable. Include the command and first error without private paths or secrets.

### Results differ from the vLLM baseline

Confirm both runs use matched output quality settings, the same prompts or workload, and comparable hardware state. Note warmup, batch size, and sampling settings.

### Tests fail locally

Run the single failing test first, note whether it needs a GPU or network access, and include the test name plus first failure. Do not update expected measurements until the cause is understood.
