# practical

[![Release CI/CD](https://github.com/Aisuko/practical/actions/workflows/release.yml/badge.svg)](https://github.com/Aisuko/practical/actions/workflows/release.yml)
[![crates.io](https://img.shields.io/crates/v/practical.svg)](https://crates.io/crates/practical)
[![GitHub release](https://img.shields.io/github/v/release/Aisuko/practical.svg)](https://github.com/Aisuko/practical/releases/latest)
[![codecov](https://codecov.io/gh/Aisuko/practical/branch/main/graph/badge.svg)](https://codecov.io/gh/Aisuko/practical)

> In the era of AI exploration, accuracy = implementation × efficiency: frameworks should be stable enough to reproduce results, like a Transformer scaling-law configuration.

Research methods in Rust: [ACPS](https://github.com/Aisuko/acps), [Ca2KG](https://github.com/Aisuko/ca2kg) and [FairToT](https://github.com/Aisuko/fair-tot).

## Install

From [crates.io](https://crates.io/crates/practical):

```sh
cargo add practical                                             # all methods
cargo add practical --no-default-features --features ca2kg     # one method
```

## Use

Works with any OpenAI-compatible API, on a Tokio runtime.

```rust,ignore
use practical::{ca2kg::Ca2kg, core::Client};

let client = Client::new("https://api.openai.com/v1", api_key, "gpt-4o-mini");
let prediction = Ca2kg::new(client).answer(question, &contexts).await?;
```

## Develop

```sh
make setup             # once: coverage tools and git hooks
make check             # what the pre-commit hook runs, tests included
make coverage-upload   # what the pre-push hook runs, no tests; needs CODECOV_TOKEN in .env
make test              # tests only, against mock servers
make fmt               # format the code
make                   # list all commands
```

## Citation

If you use practical in your research, please cite it. The metadata is also in [CITATION.cff](CITATION.cff).

```bibtex
@misc{street2026practical,
  author = {Street, Bowen},
  title  = {Bowen's publication implementation in Rust},
  year   = {2026},
  url    = {https://github.com/Aisuko/practical}
}
```
