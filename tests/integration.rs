use appledev::auth::TokenSigner;
use appledev::client::{AppleClient, ClientOptions};
use appledev::error::AppExitCode;
use appledev::output::{apply_select, parse_tsv_to_json, simplify_json_api};
use appledev::schema::build_schema;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use flate2::write::GzEncoder;
use flate2::Compression;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::pkcs8::{EncodePrivateKey, LineEnding};
use serde_json::{json, Value};
use std::io::Write;
use wiremock::matchers::{header_exists, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn make_test_key_pem() -> (String, VerifyingKey) {
    // Deterministic valid P-256 scalar for reproducible tests
    let scalar: [u8; 32] = [
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x01, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0,
        0xf0, 0x05,
    ];
    let signing = SigningKey::from_slice(&scalar).expect("valid p256 key");
    let verifying = *signing.verifying_key();
    let pem = signing
        .to_pkcs8_pem(LineEnding::LF)
        .expect("pkcs8 pem")
        .to_string();
    (pem, verifying)
}

#[test]
fn team_jwt_is_valid_es256_and_verifies() {
    let (pem, verifying) = make_test_key_pem();
    let signer = TokenSigner::new(
        "ABC1234567".into(),
        Some("11111111-2222-3333-4444-555555555555".into()),
        &pem,
    )
    .expect("signer");

    let (jwt, exp) = signer.mint_jwt(900, None).expect("mint jwt");
    let parts: Vec<&str> = jwt.split('.').collect();
    assert_eq!(parts.len(), 3);

    let header: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
    assert_eq!(header["alg"], "ES256");
    assert_eq!(header["kid"], "ABC1234567");
    assert_eq!(header["typ"], "JWT");

    let claims: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(claims["iss"], "11111111-2222-3333-4444-555555555555");
    assert!(claims.get("sub").is_none());
    assert_eq!(claims["aud"], "appstoreconnect-v1");
    assert_eq!(claims["exp"], exp);

    let sig_bytes = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
    assert_eq!(sig_bytes.len(), 64);
    let sig = Signature::from_slice(&sig_bytes).unwrap();
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    verifying
        .verify(signing_input.as_bytes(), &sig)
        .expect("signature must verify with public key");
}

#[test]
fn individual_jwt_uses_sub_user_without_iss() {
    let (pem, _) = make_test_key_pem();
    let signer = TokenSigner::new("INDIV12345".into(), None, &pem).expect("signer");
    assert!(signer.is_individual());
    let (jwt, _) = signer.mint_jwt(600, Some(&["GET /v1/apps".into()])).unwrap();
    let parts: Vec<&str> = jwt.split('.').collect();
    let claims: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert!(claims.get("iss").is_none());
    assert_eq!(claims["sub"], "user");
    assert_eq!(claims["scope"][0], "GET /v1/apps");
}

#[tokio::test]
async fn client_paginates_across_links_next() {
    let server = MockServer::start().await;
    let page2_url = format!("{}/v1/apps?cursor=page2", server.uri());

    Mock::given(method("GET"))
        .and(path("/v1/apps"))
        .and(header_exists("authorization"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{ "id": "1", "type": "apps", "attributes": { "name": "One" } }],
            "links": { "next": page2_url }
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/v1/apps"))
        .and(query_param("cursor", "page2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{ "id": "2", "type": "apps", "attributes": { "name": "Two" } }],
            "links": {}
        })))
        .mount(&server)
        .await;

    let (pem, _) = make_test_key_pem();
    let signer = TokenSigner::new("KID1".into(), Some("ISS1".into()), &pem).unwrap();
    let client = AppleClient::new(
        signer,
        ClientOptions {
            base_url: server.uri(),
            ..Default::default()
        },
    )
    .unwrap();

    let combined = client.get_paginated("/v1/apps", &[], true, 10).await.unwrap();
    let items = combined["data"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], "1");
    assert_eq!(items[1]["id"], "2");
    assert_eq!(combined["meta"]["pages_fetched"], 2);
    assert_eq!(combined["meta"]["truncated"], false);
}

#[tokio::test]
async fn client_retries_on_429_and_parses_apple_errors() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/devices"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "1"))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/v1/devices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/v1/apps/999"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "errors": [{
                "status": "404",
                "code": "NOT_FOUND",
                "title": "The specified resource does not exist",
                "detail": "There is no resource of type 'apps' with id '999'"
            }]
        })))
        .mount(&server)
        .await;

    let (pem, _) = make_test_key_pem();
    let signer = TokenSigner::new("KID1".into(), Some("ISS1".into()), &pem).unwrap();
    let client = AppleClient::new(
        signer,
        ClientOptions {
            base_url: server.uri(),
            max_retries: 2,
            ..Default::default()
        },
    )
    .unwrap();

    let ok = client.get("/v1/devices", &[]).await.unwrap();
    assert_eq!(ok["data"].as_array().unwrap().len(), 0);

    let err = client.get("/v1/apps/999", &[]).await.unwrap_err();
    assert_eq!(err.exit_code(), AppExitCode::NotFound);
    let structured = err.to_structured();
    assert_eq!(structured.code, "not_found");
    assert_eq!(structured.apple_errors.len(), 1);
}

#[tokio::test]
async fn dry_run_skips_mutating_http_call() {
    let (pem, _) = make_test_key_pem();
    let signer = TokenSigner::new("KID1".into(), Some("ISS1".into()), &pem).unwrap();
    let client = AppleClient::new(
        signer,
        ClientOptions {
            base_url: "http://127.0.0.1:1".into(), // unreachable; proves no network call made
            dry_run: true,
            ..Default::default()
        },
    )
    .unwrap();

    let preview = client
        .post("/v1/devices", json!({ "data": { "type": "devices" } }))
        .await
        .unwrap();
    assert_eq!(preview["dry_run"], true);
    assert_eq!(preview["method"], "POST");
    assert_eq!(preview["url"], "http://127.0.0.1:1/v1/devices");
}

#[test]
fn output_simplification_projection_and_gzip_tsv_reports() {
    let raw = json!({
        "data": [
            {
                "id": "123",
                "type": "apps",
                "attributes": { "name": "Charm", "bundleId": "com.example.charm" }
            }
        ]
    });
    let flat = simplify_json_api(&raw);
    assert_eq!(flat["data"][0]["id"], "123");
    assert_eq!(flat["data"][0]["bundleId"], "com.example.charm");

    let projected = apply_select(flat, &["id".into(), "bundleId".into()]);
    assert_eq!(projected["data"][0]["bundleId"], "com.example.charm");
    assert!(projected["data"][0].get("name").is_none());

    // Gzipped Apple TSV sales report
    let tsv = "Provider\tSKU\tUnits\nAPPLE\tcharm-ios\t42\n";
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(tsv.as_bytes()).unwrap();
    let gz = enc.finish().unwrap();
    let decoded = AppleClient::maybe_gunzip_to_string(&gz).unwrap();
    let rows = parse_tsv_to_json(&decoded);
    assert_eq!(rows[0]["SKU"], "charm-ios");
    assert_eq!(rows[0]["Units"], "42");
}

#[test]
fn schema_contains_core_domains_and_exit_codes() {
    let s = build_schema(None);
    assert_eq!(s["name"], "appledev");
    let names: Vec<&str> = s["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    for expected in [
        "auth",
        "api",
        "apps",
        "versions",
        "builds",
        "testflight",
        "diagnostics",
        "certs",
        "devices",
        "bundle-ids",
        "profiles",
        "users",
        "reviews",
        "iap",
        "reports",
        "xcode-cloud",
        "notary",
        "schema",
        "skill",
    ] {
        assert!(names.contains(&expected), "missing command {expected}");
    }
}
