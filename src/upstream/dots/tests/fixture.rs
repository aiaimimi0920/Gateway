use super::*;
use axum::{
    body::Body,
    extract::{Request, State},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use std::{
    collections::{HashMap, VecDeque},
    convert::Infallible,
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc;

type Capture = (axum::http::HeaderMap, Value);

struct Data {
    seen: Mutex<Vec<Capture>>,
    rounds: Mutex<VecDeque<Vec<Value>>>,
    history: Mutex<Vec<Value>>,
    output: Mutex<Option<mpsc::UnboundedSender<bytes::Bytes>>>,
    turn_number: Mutex<usize>,
    close_after_round: bool,
    status: u16,
    changed: tokio::sync::Notify,
    replies: Mutex<HashMap<String, (Duration, Value)>>,
}

pub(in crate::upstream::dots) struct Server {
    pub url: String,
    data: Arc<Data>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    pub async fn start(rounds: Vec<Vec<Value>>, close_after_round: bool) -> Self {
        Self::with_status(rounds, close_after_round, 200).await
    }

    pub async fn with_status(
        rounds: Vec<Vec<Value>>,
        close_after_round: bool,
        status: u16,
    ) -> Self {
        let data = Arc::new(Data {
            seen: Mutex::new(Vec::new()),
            rounds: Mutex::new(rounds.into()),
            history: Mutex::new(Vec::new()),
            output: Mutex::new(None),
            turn_number: Mutex::new(0),
            close_after_round,
            status,
            changed: tokio::sync::Notify::new(),
            replies: Mutex::new(HashMap::new()),
        });
        let app = Router::new()
            .route("/grpc", post(handle))
            .with_state(data.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/grpc", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self { url, data, task }
    }

    pub fn seen(&self) -> Vec<Capture> {
        self.data.seen.lock().unwrap().clone()
    }

    pub fn methods(&self) -> Vec<String> {
        self.seen()
            .iter()
            .map(|(_, body)| {
                body["method"]
                    .as_str()
                    .unwrap()
                    .rsplit('/')
                    .next()
                    .unwrap()
                    .into()
            })
            .collect()
    }

    pub async fn wait_for(&self, method: &str) {
        self.wait_for_count(method, 1).await;
    }

    pub async fn wait_for_count(&self, method: &str, count: usize) {
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let changed = self.data.changed.notified();
                if self
                    .methods()
                    .iter()
                    .filter(|name| name.as_str() == method)
                    .count()
                    >= count
                {
                    break;
                }
                changed.await;
            }
        })
        .await
        .expect("fixture method observed");
    }

    pub fn emit(&self, events: Vec<Value>) {
        emit(&self.data, events);
    }

    pub fn reply(&self, method: &str, delay: Duration, value: Value) {
        self.data
            .replies
            .lock()
            .unwrap()
            .insert(method.into(), (delay, value));
    }
}

fn turn_id(number: usize) -> String {
    if number <= 1 {
        "turn-fixture".into()
    } else {
        format!("turn-fixture-{number}")
    }
}

fn bind_round(value: &mut Value, number: usize) {
    match value {
        Value::String(text) if text == "turn-fixture" => *text = turn_id(number),
        Value::String(text) if text == "message-fixture" && number > 1 => {
            *text = format!("message-fixture-{number}")
        }
        Value::Array(values) => values
            .iter_mut()
            .for_each(|value| bind_round(value, number)),
        Value::Object(values) => values
            .values_mut()
            .for_each(|value| bind_round(value, number)),
        _ => {}
    }
}

fn emit(data: &Data, mut round: Vec<Value>) {
    let number = *data.turn_number.lock().unwrap();
    round.iter_mut().for_each(|value| bind_round(value, number));
    data.history.lock().unwrap().extend(round.iter().cloned());
    if let Some(sender) = data.output.lock().unwrap().as_ref() {
        for event in round {
            let text = format!("{event}\n");
            // Split every JSON line inside a token to test incremental decoding.
            let mid = text.len() / 2;
            let _ = sender.send(bytes::Bytes::copy_from_slice(&text.as_bytes()[..mid]));
            let _ = sender.send(bytes::Bytes::copy_from_slice(&text.as_bytes()[mid..]));
        }
    }
}

async fn handle(State(data): State<Arc<Data>>, request: Request) -> Response {
    let headers = request.headers().clone();
    let bytes = axum::body::to_bytes(request.into_body(), 5 * 1024 * 1024)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let method = body["method"]
        .as_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .to_string();
    data.seen.lock().unwrap().push((headers, body));
    data.changed.notify_one();
    if data.status != 200 {
        return (
            axum::http::StatusCode::from_u16(data.status).unwrap(),
            [("Location", "/never"), ("Retry-After", "12")],
            r#"{"error":{"message":"fixture error"}}"#,
        )
            .into_response();
    }
    let reply = data.replies.lock().unwrap().get(&method).cloned();
    if let Some((delay, value)) = reply {
        tokio::time::sleep(delay).await;
        return axum::Json(value).into_response();
    }
    if method == "Resume" {
        // The ASB saved-thread lookup cannot resume a Prewarm ephemeral thread.
        return (
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(json!({"error":{"message":"thread not found: thread-fixture"}})),
        )
            .into_response();
    }
    if method == "Prewarm" {
        data.history.lock().unwrap().clear();
        *data.turn_number.lock().unwrap() = 0;
    }
    if method == "Attach" {
        let (sender, receiver) = mpsc::unbounded_channel();
        sender
            .send(bytes::Bytes::from_static(b"{\"result\":{}}\n"))
            .unwrap();
        for event in data.history.lock().unwrap().iter() {
            sender
                .send(bytes::Bytes::from(format!("{event}\n")))
                .unwrap();
        }
        *data.output.lock().unwrap() = Some(sender);
        let stream = futures::stream::unfold(receiver, |mut receiver| async {
            receiver
                .recv()
                .await
                .map(|bytes| (Ok::<_, Infallible>(bytes), receiver))
        });
        return (
            [(axum::http::header::CONTENT_TYPE, "application/x-ndjson")],
            Body::from_stream(stream),
        )
            .into_response();
    }
    if matches!(method.as_str(), "AddUserMessage" | "RespondServerRequest") {
        if method == "AddUserMessage" {
            *data.turn_number.lock().unwrap() += 1;
        }
        let round = data.rounds.lock().unwrap().pop_front().unwrap_or_default();
        emit(&data, round);
        if data.close_after_round {
            data.output.lock().unwrap().take();
        }
    }
    axum::Json(match method.as_str() {
        "Prewarm" => json!({"thread":{"id":"thread-fixture"},"model":"fixture-model"}),
        "AddUserMessage" => json!({"turn":{"id":turn_id(*data.turn_number.lock().unwrap())}}),
        "SteerTurn" => json!({"turnId":turn_id(*data.turn_number.lock().unwrap())}),
        "ListModels" => json!({"data":{"values":[{"id":"fixture-model"}]}}),
        _ => json!({}),
    })
    .into_response()
}
