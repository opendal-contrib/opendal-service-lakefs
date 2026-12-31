# opendal-service-lakefs

[![CI](https://github.com/opendal-contrib/opendal-service-lakefs/actions/workflows/ci.yml/badge.svg)](https://github.com/opendal-contrib/opendal-service-lakefs/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/opendal-service-lakefs.svg)](https://crates.io/crates/opendal-service-lakefs)
[![docs.rs](https://docs.rs/opendal-service-lakefs/badge.svg)](https://docs.rs/opendal-service-lakefs)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://github.com/opendal-contrib/opendal-service-lakefs/blob/main/LICENSE)

`opendal-service-lakefs` provides access to repositories managed by lakeFS for
applications built with [Apache OpenDAL™](https://opendal.apache.org/).

> **Note:** This project is independently developed, released, and
> community-maintained outside the Apache Software Foundation (ASF) under
> `opendal-contrib`. It is derived from the Apache OpenDAL lakeFS service.
> The Apache OpenDAL PMC does not maintain, audit, endorse, provide user
> support, or handle security/CVE reports for this project. Apache OpenDAL,
> OpenDAL, and Apache are trademarks of the Apache Software Foundation.

## Compatibility

| `opendal-service-lakefs` | `opendal-core` |
| --- | --- |
| 0.60 | 0.60 |

## Use with `opendal-core`

Add the split crates directly:

```shell
cargo add opendal-core opendal-service-lakefs
```

Pass a configured `Lakefs` builder to `Operator::new`:

```rust
use opendal_core::{Operator, OperatorRegistry, Result};
use opendal_service_lakefs::{Lakefs, register_lakefs_service};

fn build_operator(builder: Lakefs) -> Result<Operator> {
    Operator::new(builder)
}

fn build_from_uri() -> Result<Operator> {
    register_lakefs_service(OperatorRegistry::get());
    Operator::from_uri((
        "lakefs://api.example.com/sample-repo/main/data",
        [("username", "xxx"), ("password", "xxx")],
    ))
}
```

`register_lakefs_service` registers the `lakefs` URI scheme with the global
`OperatorRegistry`, enabling scheme-driven construction through
`Operator::from_uri`. Direct construction through `Operator::new` does not
require registration. The service requires a full URI with a repository path;
a bare `lakefs` scheme is rejected even if a `repository` option is provided.
In the URI above, the authority selects the HTTPS endpoint, the first path
segment selects the repository, the second selects the branch, and the
remaining path becomes the root. Pass credentials as `username` and
`password` options.

Services that send HTTP requests also require an HTTP transport in
`OperationContext`. See the
[`opendal-core` composition example](https://crates.io/crates/opendal-core).

## Configuration

The builder accepts `endpoint`, `repository`, `branch`, `root`, `username`,
and `password`. `endpoint`, `repository`, `username`, and `password` are
required. `branch` defaults to `main`, and `root` defaults to `/`.

## Behavior tests

`tests/lakefs.rs` is an ignored integration test that exercises write, stat,
range reads, copy, paginated relative listing, directory markers, and delete
against a real lakeFS server. It creates and removes its own disposable
repository, branch, and roots.

Run it locally against a disposable official lakeFS quickstart container with
local metadata and storage on an isolated loopback port:

```shell
bash tests/run-lakefs.sh
```

The script starts the pinned `treeverse/lakefs:1.89.1` container with
`run --quickstart`, waits for its health endpoint, reads the quickstart
credentials from its startup output, runs the ignored test, and removes the
container and its data on exit. It uses only loopback and job-local state; no
shared services or external credentials are required.

## Documentation

- [Rust API documentation](https://docs.rs/opendal-service-lakefs)
- [crates.io package](https://crates.io/crates/opendal-service-lakefs)
- [lakeFS HTTP API reference](https://docs.lakefs.io/reference/api.html)

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](https://github.com/opendal-contrib/opendal-service-lakefs/blob/main/LICENSE) and [NOTICE](https://github.com/opendal-contrib/opendal-service-lakefs/blob/main/NOTICE).
