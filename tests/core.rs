use practical::core::{Client, Error, Message, boxed, metrics};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn server(route: &str, response: ResponseTemplate) -> (MockServer, Client) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .respond_with(response)
        .mount(&server)
        .await;
    let client = Client::new(server.uri(), "key", "model");
    (server, client)
}

#[tokio::test]
async fn chat_sends_model_key_and_limit() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", "Bearer key"))
        .and(body_partial_json(
            json!({"model": "model", "max_tokens": 7}),
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"choices": [{"message": {"content": "hi"}}]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::new(format!("{}/", server.uri()), "key", "model").max_tokens(7);
    let messages = [Message::system("s"), Message::user("u")];
    assert_eq!(client.chat(&messages, 0.0).await.unwrap(), "hi");
}

#[tokio::test]
async fn chat_reports_api_errors_and_empty_replies() {
    let (_server, client) = server(
        "/chat/completions",
        ResponseTemplate::new(429).set_body_string("slow down"),
    )
    .await;
    let error = client.chat(&[], 0.0).await.unwrap_err();
    assert!(matches!(error, Error::Api { status: 429, ref body } if body == "slow down"));

    let (_server, client) = self::server(
        "/chat/completions",
        ResponseTemplate::new(200).set_body_json(json!({"choices": []})),
    )
    .await;
    assert!(matches!(
        client.chat(&[], 0.0).await,
        Err(Error::Response(_))
    ));
}

#[tokio::test]
async fn embeddings_are_returned_in_input_order() {
    let body = json!({"data": [
        {"index": 1, "embedding": [2.0]},
        {"index": 0, "embedding": [1.0]},
    ]});
    let (_server, client) = server(
        "/embeddings",
        ResponseTemplate::new(200).set_body_json(body),
    )
    .await;
    let client = client.embedding_model("embedder");
    let inputs = ["a".to_owned(), "b".to_owned()];
    assert_eq!(client.embed(&inputs).await.unwrap(), [vec![1.0], vec![2.0]]);
    assert!(matches!(
        client.embed(&inputs[..1]).await,
        Err(Error::Response(_))
    ));
}

#[test]
fn boxed_takes_the_last_box() {
    assert_eq!(boxed(r"\boxed{a} then \boxed{ b }"), Some("b"));
    assert_eq!(boxed(r"\boxed{\frac{1}{2}}"), Some(r"\frac{1}{2}"));
    assert_eq!(boxed(r"\boxed{{Italian}}"), Some("Italian"));
    assert_eq!(boxed("no box"), None);
    assert_eq!(boxed(r"\boxed{open"), None);
}

#[test]
fn calibration_metrics() {
    let samples = [(1.0, true), (0.0, true)];
    assert_eq!(metrics::brier(&samples), Some(0.5));
    assert_eq!(metrics::ece(&samples, 10), Some(0.5));
    assert_eq!(metrics::brier(&[]), None);
    assert_eq!(metrics::ece(&[], 10), None);
    assert_eq!(metrics::ece(&samples, 0), None);
}
