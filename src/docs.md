This service accesses [lakeFS](https://lakefs.io/) repositories through the
[lakeFS HTTP API](https://docs.lakefs.io/reference/api.html).

## Capabilities

- [ ] create_dir
- [x] stat
- [x] read
- [x] write
- [x] delete
- [x] list
- [x] copy
- [ ] rename
- [ ] presign

Reads support `if_match` and `if_none_match` with an ETag returned by lakeFS.
The `if_match` check uses the download response ETag before exposing the body.

Inspect the effective capability set with [`opendal_core::Operator::info`] and
[`opendal_core::OperatorInfo::capability`] after building an operator.

## Configuration

Use [`crate::LakefsConfig`] for serializable configuration and this builder's
methods for direct construction. `endpoint`, `repository`, `username`, and
`password` are required. `branch` defaults to `main`, and `root` defaults to
`/`.

## Examples

### Via Builder

```rust,no_run
use opendal_core::Operator;
use opendal_core::Result;
use opendal_service_lakefs::Lakefs;

fn build_operator() -> Result<Operator> {
    // Create Lakefs backend builder
    let builder = Lakefs::default()
        // set the type of Lakefs endpoint
        .endpoint("https://lakefs.example.com")
        // set the id of Lakefs repository
        .repository("sample-repo")
        // set the branch of Lakefs repository
        .branch("main")
        // set the username for accessing the repository
        .username("xxx")
        // set the password for accessing the repository
        .password("xxx");

    Operator::new(builder)
}
```

This example constructs an operator without performing I/O. Services that send
HTTP requests require an HTTP transport in [`opendal_core::OperationContext`]
before calling operations such as `stat` or `read`. See the
[`opendal-core` composition example](https://crates.io/crates/opendal-core).
