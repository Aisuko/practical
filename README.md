# practical

Prompt-based research methods in Rust: [ACPS](https://github.com/Aisuko/acps), [Ca2KG](https://github.com/Aisuko/ca2kg) and [FairToT](https://github.com/Aisuko/fair-tot).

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
make setup             # once: coverage tool and git hook
make check             # everything the pre-commit hook runs
make test              # tests only, against mock servers
make fmt               # format the code
make                   # list all commands
```

## Release

```sh
make login             # once: crates.io API token
make publish-dry-run   # verify the packages
make publish           # upload to crates.io (cannot be undone)
```
