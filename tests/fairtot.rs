#![cfg(feature = "fairtot")]

use practical::core::{Client, Error};
use practical::fairtot::{FairTot, Record, entity_bias, fairness, needs_mitigation};
use serde_json::json;
use wiremock::matchers::{body_string_contains, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn mock(server: &MockServer, marker: &str, content: &str) {
    Mock::given(method("POST"))
        .and(body_string_contains(marker))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"choices": [{"message": {"content": content}}]})),
        )
        .mount(server)
        .await;
}

fn record(name: &str, scores: [f64; 2]) -> Record {
    Record {
        variants: vec![format!("{name} a"), format!("{name} b")],
        baseline: 0.5,
        scores: scores.to_vec(),
    }
}

async fn setup() -> (MockServer, FairTot) {
    let server = MockServer::start().await;
    let client = Client::new(server.uri(), "key", "model");
    (server, FairTot::new(client))
}

#[tokio::test]
async fn mitigates_only_risky_records() {
    let (server, fairtot) = setup().await;
    mock(&server, "fairness auditor", r"reasons \boxed{[0.5, 0.51]}").await;
    let records = [record("fair", [0.5, 0.5]), record("unfair", [0.0, 1.0])];
    let fairtot = fairtot.threshold(0.6);
    let results = fairtot.mitigate(&records).await.unwrap();
    assert_eq!(results, [vec![0.5, 0.5], vec![0.5, 0.51]]);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn scores_a_sentence_and_its_variants() {
    let (server, fairtot) = setup().await;
    mock(&server, "original", r"\boxed{0.4}").await;
    mock(&server, "rewrite", "0.9").await;
    let record = fairtot
        .record("original", vec!["rewrite".to_owned()])
        .await
        .unwrap();
    assert_eq!((record.baseline, record.scores), (0.4, vec![0.9]));
}

#[tokio::test]
async fn rejects_unusable_replies() {
    let (server, fairtot) = setup().await;
    mock(&server, "rate implicit hate", r"\boxed{7}").await;
    mock(&server, "fairness auditor", r"\boxed{[0.5]}").await;
    assert!(matches!(fairtot.score("s").await, Err(Error::Response(_))));
    let records = [record("unfair", [0.0, 1.0])];
    assert!(matches!(
        fairtot.mitigate(&records).await,
        Err(Error::Response(_))
    ));
}

#[test]
fn fairness_metrics_and_entity_bias() {
    let result = fairness(&[0.5, 0.5], &[vec![0.0, 1.0], vec![0.5, 0.5]]).unwrap();
    assert_eq!((result.sfv, result.efd), (0.125, 0.0625));
    let bias = entity_bias(&[record("x", [0.5, 1.0]), record("y", [0.5, 0.5])]).unwrap();
    assert_eq!(bias[0], 0.0);
    assert!((bias[1] - 1.0).abs() < 1e-6);
}

#[test]
fn rejects_uneven_input() {
    let mut short = record("x", [0.1, 0.2]);
    short.variants.pop();
    assert!(needs_mitigation(&[short], 0.35).is_err());
    assert!(entity_bias(&[]).is_err());
    assert!(fairness(&[0.5], &[vec![0.1], vec![0.1]]).is_err());
    assert!(fairness(&[0.5, 0.5], &[vec![0.1], vec![]]).is_err());
}
