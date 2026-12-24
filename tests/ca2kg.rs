#![cfg(feature = "ca2kg")]

use practical::ca2kg::Ca2kg;
use practical::core::{Client, Error};
use serde_json::json;
use wiremock::matchers::{body_string_contains, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn reply(content: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(json!({"choices": [{"message": {"content": content}}]}))
}

async fn pipeline(score: &str) -> (MockServer, Ca2kg) {
    let server = MockServer::start().await;
    for (marker, content) in [
        ("Use the provided contexts", r"\boxed{Rome}"),
        ("improper use of the retrieved", r"\boxed{Rome}"),
        ("quality of the referred", "Milan"),
        ("3 candidate guesses", score),
    ] {
        Mock::given(method("POST"))
            .and(body_string_contains(marker))
            .respond_with(reply(content))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = Client::new(server.uri(), "key", "model");
    (server, Ca2kg::new(client))
}

#[tokio::test]
async fn picks_the_most_stable_answer() {
    let score = r#"```json
{"answers": ["Rome", "Milan"], "baseline": [0.6, 0.4], "cf_use": [0.6, 0.0], "cf_qual": [0.6, 0.8]}
```"#;
    let (_server, ca2kg) = pipeline(score).await;
    let prediction = ca2kg
        .answer("Capital of Italy?", &["Italy capital Rome".to_owned()])
        .await
        .unwrap();
    assert_eq!(prediction.answer, "Rome");
    assert!((prediction.confidence - 0.6).abs() < 1e-9);
    assert_eq!(prediction.guesses, ["Rome", "Rome", "Milan"]);
}

#[tokio::test]
async fn rejects_unusable_scores() {
    for score in [
        "no json",
        "} {",
        r#"{"answers": ["a"]}"#,
        r#"{"answers": ["a"], "baseline": [], "cf_use": [1], "cf_qual": [1]}"#,
        r#"{"answers": [], "baseline": [], "cf_use": [], "cf_qual": []}"#,
    ] {
        let (_server, ca2kg) = pipeline(score).await;
        let error = ca2kg.answer("q", &[]).await.unwrap_err();
        assert!(matches!(error, Error::Response(_)), "{score}");
    }
}
