// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

use std::collections::BTreeMap;
use std::env;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use http::Method;
use http::Request;
use http::StatusCode;
use http::header;
use opendal_core::Buffer;
use opendal_core::EntryMode;
use opendal_core::ErrorKind;
use opendal_core::HttpTransporter;
use opendal_core::OperationContext;
use opendal_core::Operator;
use opendal_core::Result;
use opendal_core::raw::format_authorization_by_basic;
use opendal_http_transport_reqwest::ReqwestTransport;
use opendal_service_lakefs::Lakefs;
use opendal_testkit::ReadAction;
use opendal_testkit::ReadChecker;
use opendal_testkit::WriteChecker;

async fn api_request(
    transport: &HttpTransporter,
    method: Method,
    url: &str,
    auth: &str,
    body: Option<&serde_json::Value>,
) -> Result<(StatusCode, Vec<u8>)> {
    let mut builder = Request::builder()
        .method(method)
        .uri(url)
        .header(header::AUTHORIZATION, auth);

    let body = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Buffer::from(serde_json::to_vec(value).expect("JSON body must serialize"))
        }
        None => Buffer::new(),
    };
    let req = builder.body(body).expect("request must build");
    let resp = transport.send(req).await?;
    let status = resp.status();
    let body = resp.into_body().to_bytes().to_vec();
    Ok((status, body))
}

fn expect_status(status: StatusCode, expected: StatusCode, body: &[u8], operation: &str) {
    assert_eq!(
        status,
        expected,
        "{operation} returned {status}: {}",
        String::from_utf8_lossy(body)
    );
}

#[tokio::test]
#[ignore = "requires a lakeFS server; see README.md"]
async fn lakefs_behavior() -> Result<()> {
    let endpoint = env::var("OPENDAL_LAKEFS_ENDPOINT")
        .expect("OPENDAL_LAKEFS_ENDPOINT must be set to the lakeFS endpoint; see README.md");
    let username = env::var("OPENDAL_LAKEFS_USERNAME")
        .expect("OPENDAL_LAKEFS_USERNAME must be set to a lakeFS access key; see README.md");
    let password = env::var("OPENDAL_LAKEFS_PASSWORD")
        .expect("OPENDAL_LAKEFS_PASSWORD must be set to a lakeFS secret key; see README.md");

    let endpoint = endpoint.trim_end_matches('/').to_string();
    let auth = format_authorization_by_basic(&username, &password)?;
    let transport = HttpTransporter::new(ReqwestTransport::default());

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();
    let run_id = format!("{}-{nanos}", std::process::id());
    let repository = format!("opendal-test-{run_id}");
    let branch = format!("behavior-{run_id}");
    let root = format!("suite-{run_id}/");

    // Create a disposable repository and branch for this run. The repository
    // uses lakeFS's local storage namespace, so all data stays inside the
    // job-local lakeFS instance.
    let (status, body) = api_request(
        &transport,
        Method::POST,
        &format!("{endpoint}/api/v1/repositories"),
        &auth,
        Some(&serde_json::json!({
            "name": repository,
            "storage_namespace": format!("local://{repository}"),
        })),
    )
    .await?;
    expect_status(status, StatusCode::CREATED, &body, "create repository");

    let (status, body) = api_request(
        &transport,
        Method::POST,
        &format!("{endpoint}/api/v1/repositories/{repository}/branches"),
        &auth,
        Some(&serde_json::json!({
            "name": branch,
            "source": "main",
        })),
    )
    .await?;
    expect_status(status, StatusCode::CREATED, &body, "create branch");

    let context = OperationContext::new().with_http_transport(transport.clone());
    let op = Operator::new(
        Lakefs::default()
            .endpoint(&endpoint)
            .repository(&repository)
            .branch(&branch)
            .root(&root)
            .username(&username)
            .password(&password),
    )?
    .with_context(context);

    let capability = op.info().capability();
    assert!(capability.stat());
    assert!(capability.read());
    assert!(capability.write());
    assert!(capability.delete());
    assert!(capability.list());
    assert!(capability.copy());

    let root_meta = op.stat("/").await?;
    assert_eq!(root_meta.mode(), EntryMode::DIR);
    assert_eq!(
        op.stat("missing.txt").await.unwrap_err().kind(),
        ErrorKind::NotFound
    );

    // Write a chunked checker payload, then verify full read and stat metadata.
    let write_checker = WriteChecker::new(vec![17, 29, 43, 7]);
    let payload = write_checker
        .chunks()
        .iter()
        .flat_map(|chunk| chunk.iter().copied())
        .collect::<Vec<u8>>();
    let object_path = "data/object.bin";
    let written_meta = op.write(object_path, payload.clone()).await?;
    assert_eq!(written_meta.content_length(), payload.len() as u64);

    let stat_meta = op.stat(object_path).await?;
    assert_eq!(stat_meta.mode(), EntryMode::FILE);
    assert_eq!(stat_meta.content_length(), payload.len() as u64);
    assert!(stat_meta.etag().is_some());

    let full = op.read(object_path).await?;
    write_checker.check(full.to_bytes().as_ref());

    // Use the testkit reader checker and assert every requested range has the
    // exact requested length, including a range ending at EOF.
    let mut read_checker = ReadChecker::new(257);
    let range_path = "data/ranges.bin";
    let expected = read_checker.data();
    op.write(range_path, expected.clone()).await?;

    let reader = op.reader(range_path).await?;
    let actions = [
        ReadAction::Read(0, 1),
        ReadAction::Read(19, 64),
        ReadAction::Read(200, 32),
        ReadAction::Read(64, 48),
        ReadAction::Read(241, 16),
    ];
    read_checker.check(reader.clone(), &actions).await;

    for action in actions {
        let ReadAction::Read(offset, size) = action;
        let actual = reader.read(offset as u64..(offset + size) as u64).await?;
        assert_eq!(actual.len(), size, "offset={offset}, size={size}");
        assert_eq!(actual.to_bytes().as_ref(), &expected[offset..offset + size]);
    }

    let direct_range = op.read_with(range_path).range(100..180).await?;
    assert_eq!(direct_range.len(), 80);
    assert_eq!(direct_range.to_bytes().as_ref(), &expected[100..180]);

    // Copy the object and verify the new key's metadata and contents.
    let copy_path = "names/detached-copy.bin";
    let copy_meta = op.copy(object_path, copy_path).await?;
    assert_eq!(copy_meta.content_length(), payload.len() as u64);
    let copied_meta = op.stat(copy_path).await?;
    assert_eq!(copied_meta.mode(), EntryMode::FILE);
    assert_eq!(copied_meta.content_length(), payload.len() as u64);
    let copied = op.read(copy_path).await?;
    write_checker.check(copied.to_bytes().as_ref());

    // Listing returns paths relative to the configured root. Verify
    // non-recursive directory entries, recursive file entries, and paging.
    let top = op
        .list("/")
        .await?
        .into_iter()
        .map(|entry| (entry.path().to_string(), entry.metadata().mode()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        top,
        BTreeMap::from([
            ("data/".to_string(), EntryMode::DIR),
            ("names/".to_string(), EntryMode::DIR),
        ])
    );

    let nested = op
        .list("names/")
        .await?
        .into_iter()
        .map(|entry| entry.path().to_string())
        .collect::<Vec<_>>();
    assert_eq!(nested, vec![copy_path.to_string()]);

    let recursive = op
        .list_with("/")
        .recursive(true)
        .await?
        .into_iter()
        .filter(|entry| entry.metadata().is_file())
        .map(|entry| entry.path().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        recursive,
        vec![
            object_path.to_string(),
            range_path.to_string(),
            copy_path.to_string(),
        ]
    );

    let paged = op
        .list_with("/")
        .recursive(true)
        .limit(2)
        .await?
        .into_iter()
        .filter(|entry| entry.metadata().is_file())
        .map(|entry| entry.path().to_string())
        .collect::<Vec<_>>();
    assert_eq!(paged, recursive);

    // Delete an object and verify read/stat and listing reflect the removal.
    op.delete(object_path).await?;
    assert_eq!(
        op.stat(object_path).await.unwrap_err().kind(),
        ErrorKind::NotFound
    );
    assert_eq!(
        op.read(object_path).await.unwrap_err().kind(),
        ErrorKind::NotFound
    );
    op.delete(object_path).await?;

    let remaining = op
        .list_with("/")
        .recursive(true)
        .await?
        .into_iter()
        .filter(|entry| entry.metadata().is_file())
        .map(|entry| entry.path().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        remaining,
        vec![range_path.to_string(), copy_path.to_string()]
    );

    // Remove the disposable repository; the job-local lakeFS instance is
    // discarded by the test fixture/CI cleanup.
    let (status, body) = api_request(
        &transport,
        Method::DELETE,
        &format!("{endpoint}/api/v1/repositories/{repository}?force=true"),
        &auth,
        None,
    )
    .await?;
    expect_status(status, StatusCode::NO_CONTENT, &body, "delete repository");

    Ok(())
}
