//! Testes de `api.rs`: pedidos HTTP completos, sem abrir uma porta.

use super::*;
use axum::http::Request;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Server {
    dir: tempfile::TempDir,
    state: Shared,
    router: Router,
}

impl Server {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let state = Arc::new(AppState::new(dir.path(), Duration::from_secs(3600)).unwrap());
        let router = router(Arc::clone(&state), Arc::new(["localhost".to_string()]));
        Self { dir, state, router }
    }

    async fn send(&self, method: &str, uri: &str, body: Body) -> (StatusCode, HeaderMap, Vec<u8>) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("host", "localhost:8080")
            .header("origin", "http://localhost:8080")
            .header("content-type", "application/json")
            .body(body)
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        (parts.status, parts.headers, bytes.to_vec())
    }

    async fn json(&self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let (status, _, bytes) = self.send(method, uri, Body::from(body.to_string())).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn upload(&self, name: &str, content: &str) -> Uuid {
        let uri = format!("/api/files?name={name}");
        let (status, _, body) = self
            .send("POST", &uri, Body::from(content.to_string()))
            .await;
        assert_eq!(status, StatusCode::OK);
        let v: Value = serde_json::from_slice(&body).unwrap();
        v["id"].as_str().unwrap().parse().unwrap()
    }

    /// Converte e devolve o último evento recebido.
    async fn convert(&self, job: Uuid, inputs: &[Uuid], target: &str) -> Value {
        let body = json!({
            "jobId": job, "inputs": inputs,
            "profile": ereader_core::profile::x4_classic(),
            "options": { "target": target },
        });
        let (status, _, bytes) = self
            .send("POST", "/api/jobs", Body::from(body.to_string()))
            .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "{}",
            String::from_utf8_lossy(&bytes)
        );
        let text = String::from_utf8(bytes).unwrap();
        serde_json::from_str(text.lines().last().unwrap()).unwrap()
    }
}

#[tokio::test]
async fn text_goes_from_upload_to_download() {
    let s = Server::new();
    let id = s.upload("Um%20livro.txt", "Olá, mundo.\n\nFim.").await;
    let (status, info) = s
        .json("POST", &format!("/api/files/{id}/inspect"), json!({}))
        .await;
    assert_eq!((status, &info["format"]), (StatusCode::OK, &json!("txt")));

    let job = Uuid::new_v4();
    let last = s.convert(job, &[id], "epub").await;
    assert_eq!(last["event"], "done", "{last}");
    let output = &last["data"]["outputs"][0];
    assert_eq!(output["name"], "Um livro.epub");

    let uri = format!("/api/outputs/{job}/Um%20livro.epub");
    let (status, headers, bytes) = s.send("GET", &uri, Body::empty()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(output["bytes"], json!(bytes.len()));
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename*=UTF-8''Um%20livro.epub"
    );
    assert_eq!(
        output["sha256"],
        json!(ereader_core::hash::sha256_bytes(&bytes))
    );

    let (_, history) = s.json("GET", "/api/history", json!(null)).await;
    assert_eq!(history[0]["status"], "success");
    assert_eq!(history[0]["available"], true);
    assert_eq!(history[0]["sources"][0]["name"], "Um livro.txt");

    let (status, _) = s.json("DELETE", "/api/history", json!(null)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = s.send("GET", &uri, Body::empty()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn failures_reach_the_client_and_leave_no_files() {
    let s = Server::new();
    let id = s.upload("ruim.pdf", "isto não é um PDF").await;
    let job = Uuid::new_v4();
    let last = s.convert(job, &[id], "xtc").await;
    assert_eq!(last["event"], "error");
    assert!(!s.state.files.exists(Kind::Output, job));
    let (_, history) = s.json("GET", "/api/history", json!(null)).await;
    assert_eq!(history[0]["status"], "error");
    assert_eq!(history[0]["available"], false);

    // Depois de removido da fila, o envio não pode mais ser usado.
    s.json("DELETE", &format!("/api/files/{id}"), json!(null))
        .await;
    let (status, e) = s
        .json("POST", &format!("/api/files/{id}/inspect"), json!({}))
        .await;
    assert_eq!(
        (status, &e["code"]),
        (StatusCode::NOT_FOUND, &json!("not_found"))
    );
}

#[tokio::test]
async fn closing_the_connection_cancels_the_conversion() {
    let s = Server::new();
    // Ocupa a vez: a conversão fica esperando até a conexão ser fechada.
    let busy = s.state.slot.acquire().await.unwrap();
    let id = s.upload("a.txt", "texto").await;
    let job = Uuid::new_v4();
    let body = json!({
        "jobId": job, "inputs": [id],
        "profile": ereader_core::profile::x4_classic(), "options": { "target": "pdf" },
    });
    let request = Request::post("/api/jobs")
        .header("host", "localhost")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = s.router.clone().oneshot(request).await.unwrap();
    drop(response);
    drop(busy);
    for _ in 0..100 {
        let (_, history) = s.json("GET", "/api/history", json!(null)).await;
        if let Some(entry) = history.get(0) {
            assert_eq!(entry["status"], "cancelled");
            assert!(!s.state.files.exists(Kind::Output, job));
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("a conversão não terminou");
}

#[tokio::test]
async fn uploads_respect_the_limit_and_the_formats() {
    let s = Server::new();
    let (_, mut settings) = s.json("GET", "/api/settings", json!(null)).await;
    settings["limits"]["maxFileBytes"] = json!(1024 * 1024);
    let (status, _) = s.json("PUT", "/api/settings", settings).await;
    assert_eq!(status, StatusCode::OK);

    // Sem Content-Length: o limite precisa valer durante o recebimento.
    let chunks = (0..32).map(|_| Ok::<_, std::io::Error>(vec![b'x'; 64 * 1024]));
    let body = Body::from_stream(futures_util::stream::iter(chunks));
    let (status, _, _) = s.send("POST", "/api/files?name=a.txt", body).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let left = std::fs::read_dir(s.dir.path().join("files/uploads")).unwrap();
    assert_eq!(left.count(), 0, "envio recusado não deixa sobras");

    let (status, _, _) = s
        .send("POST", "/api/files?name=a.exe", Body::from("x"))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn several_conversions_become_one_archive() {
    let s = Server::new();
    let mut jobs = Vec::new();
    for _ in 0..2 {
        let id = s.upload("nota.txt", "texto").await;
        let job = Uuid::new_v4();
        assert_eq!(s.convert(job, &[id], "epub").await["event"], "done");
        jobs.push(job);
    }
    let (status, archive) = s
        .json("POST", "/api/archives", json!({ "jobs": jobs }))
        .await;
    assert_eq!(status, StatusCode::OK);
    let id = archive["id"].as_str().unwrap();
    let uri = format!("/api/archives/{id}/eReader%20Convert.zip");
    let (status, _, bytes) = s.send("GET", &uri, Body::empty()).await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(b"PK"));
}

#[tokio::test]
async fn requests_from_other_sites_are_refused() {
    let s = Server::new();
    for (host, origin) in [
        ("localhost", "https://evil.example"),
        ("evil.example", "http://evil.example"),
    ] {
        let request = Request::delete("/api/history")
            .header("host", host)
            .header("origin", origin)
            .body(Body::empty())
            .unwrap();
        let response = s.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn health_does_not_depend_on_the_allowed_hosts() {
    let s = Server::new();
    let request = Request::get("/api/health")
        .header("host", "outro-nome")
        .body(Body::empty())
        .unwrap();
    let response = s.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn presets_are_saved_and_removed() {
    let s = Server::new();
    let preset = json!({ "id": "", "name": "  Mangá ", "profileId": "x", "options": {} });
    let (_, list) = s.json("POST", "/api/presets", preset).await;
    assert_eq!(list[0]["name"], "Mangá");
    let id = list[0]["id"].as_str().unwrap();
    let (_, list) = s
        .json("DELETE", &format!("/api/presets/{id}"), json!(null))
        .await;
    assert_eq!(list, json!([]));
    let blank = json!({ "id": "", "name": " ", "profileId": "x", "options": {} });
    let (status, _) = s.json("POST", "/api/presets", blank).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}
