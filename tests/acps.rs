#![cfg(feature = "acps")]

use practical::acps::{Acps, Demo};
use practical::core::{Client, Error};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn chat(content: String) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(json!({"choices": [{"message": {"content": content}}]}))
}

/// Texts containing "north" and "south" embed to opposite directions. The
/// improvement step answers according to the reasoning path it was given.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/embeddings"))
        .respond_with(|request: &Request| {
            let body: Value = request.body_json().unwrap();
            let data: Vec<Value> = body["input"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, text)| {
                    let x = if text.as_str().unwrap().contains("north") {
                        1.0
                    } else {
                        -1.0
                    };
                    json!({"index": i, "embedding": [x, 0.5]})
                })
                .collect();
            ResponseTemplate::new(200).set_body_json(json!({ "data": data }))
        })
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(|request: &Request| {
            let body: Value = request.body_json().unwrap();
            let user = body["messages"][1]["content"].as_str().unwrap();
            let answer = match user.split_once("Test Example") {
                Some((_, test)) if test.contains("north") => "N",
                Some(_) => "S",
                None => "north",
            };
            chat(format!("thinking \\boxed{{{answer}}}"))
        })
        .mount(&server)
        .await;
    server
}

fn demo(wrong: &str) -> Demo {
    Demo {
        question: format!("demo {wrong}"),
        context: Some("demo context".to_owned()),
        wrong_reasoning: wrong.to_owned(),
        correct_reasoning: r"fixed \boxed{ok}".to_owned(),
    }
}

async fn prompts(server: &MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter_map(|r| {
            let body: Value = r.body_json().unwrap();
            body["messages"][1]["content"].as_str().map(str::to_owned)
        })
        .collect()
}

#[tokio::test]
async fn votes_by_cluster_size_with_demos_and_context() {
    let server = server().await;
    let client = Client::new(server.uri(), "key", "model");
    let demos = vec![demo("south one"), demo("north one")];
    let acps = Acps::new(client, demos)
        .task("geography")
        .clusters(2)
        .samples(2);
    let paths = ["south a", "north a", "north b"].map(str::to_owned);
    let prediction = acps
        .answer_from("which way?", Some("a map"), &paths)
        .await
        .unwrap();
    assert_eq!(prediction.answer, "N");
    assert!((prediction.probability - 2.0 / 3.0).abs() < 1e-9);

    let prompts = prompts(&server).await;
    assert_eq!(prompts.len(), 4);
    assert!(
        prompts
            .iter()
            .all(|p| p.contains("E: The context is: a map"))
    );
    // The most similar demonstration comes first.
    let north = prompts
        .iter()
        .find(|p| p.contains("path is: north a"))
        .unwrap();
    assert!(north.find("demo north one") < north.find("demo south one"));
}

#[tokio::test]
async fn samples_sketches_and_answers_without_context() {
    let server = server().await;
    let client = Client::new(server.uri(), "key", "model");
    let acps = Acps::new(client, Vec::new()).paths(3).clusters(1);
    let prediction = acps.answer("which way?", None).await.unwrap();
    assert_eq!(prediction.answer, "N");
    assert_eq!(prediction.probability, 1.0);
    assert!(
        prompts(&server)
            .await
            .iter()
            .all(|p| !p.contains("context"))
    );
}

#[tokio::test]
async fn rejects_too_few_paths() {
    let client = Client::new("http://localhost", "key", "model");
    let error = Acps::new(client, Vec::new())
        .answer_from("q", None, &[])
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Input(_)));
}
