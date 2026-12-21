use nijika_core::config::NijikaConfig;
use nijika_core::resolver::{HttpResponse, QueryOptions};
use nijika_core::{MavenCoordinate, MavenRepository, NijikaError, Resolver, Transport};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

const XML: &str = include_str!("fixtures/repository.xml");
#[derive(Default)]
struct State {
    responses: HashMap<String, VecDeque<Result<HttpResponse, NijikaError>>>,
    calls: HashMap<String, usize>,
    active: usize,
    peak: usize,
    delays: Vec<Duration>,
}
#[derive(Clone, Default)]
struct Scripted(Arc<Mutex<State>>);
impl Scripted {
    fn push(&self, id: &str, response: Result<HttpResponse, NijikaError>) {
        self.push_path(id, "org/example/demo/maven-metadata.xml", response);
    }

    fn push_path(&self, id: &str, path: &str, response: Result<HttpResponse, NijikaError>) {
        self.0
            .lock()
            .unwrap()
            .responses
            .entry(format!("https://example.org/{id}/{path}"))
            .or_default()
            .push_back(response);
    }
}
impl Transport for Scripted {
    async fn get(&self, url: &str, _timeout: Duration) -> Result<HttpResponse, NijikaError> {
        {
            let mut state = self.0.lock().unwrap();
            state.active += 1;
            state.peak = state.peak.max(state.active);
            *state.calls.entry(url.into()).or_default() += 1;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
        let mut state = self.0.lock().unwrap();
        state.active -= 1;
        state
            .responses
            .get_mut(url)
            .and_then(VecDeque::pop_front)
            .expect("unexpected request")
    }
    async fn sleep(&self, duration: Duration) {
        self.0.lock().unwrap().delays.push(duration);
    }
}
fn ok(xml: &str) -> Result<HttpResponse, NijikaError> {
    Ok(HttpResponse {
        status: 200,
        body: xml.into(),
    })
}
fn coordinate() -> MavenCoordinate {
    MavenCoordinate::new("org.example", "demo", None).unwrap()
}
fn add(resolver: &mut Resolver<Scripted>, id: &str, priority: i32) {
    let mut repository = MavenRepository::new(id, format!("https://example.org/{id}/")).unwrap();
    repository.priority = priority;
    resolver.add_repository(repository).unwrap();
}
#[tokio::test]
async fn aggregation_retains_provenance_partial_failures_and_priority() {
    let transport = Scripted::default();
    transport.push("high", ok(XML));
    transport.push(
        "low",
        ok("<metadata><versioning><versions>
            <version>2.0</version><version>3.0</version><version>0-2</version>
        </versions></versioning></metadata>"),
    );
    transport.push(
        "broken",
        Ok(HttpResponse {
            status: 404,
            body: String::new(),
        }),
    );
    let mut resolver = Resolver::new(transport.clone());
    resolver
        .set_options(QueryOptions {
            concurrency: 2,
            retries: 0,
            timeout_ms: 100,
        })
        .unwrap();
    add(&mut resolver, "low", 0);
    add(&mut resolver, "broken", 0);
    add(&mut resolver, "high", 10);
    let result = resolver.get_versions(&coordinate(), None).await.unwrap();
    assert_eq!(
        result
            .versions
            .iter()
            .map(|v| v.version.as_str())
            .collect::<Vec<_>>(),
        ["0-2", "1.0", "2.0-rc1", "2.0", "3.0"]
    );
    assert_eq!(result.versions[0].repositories, ["low"]);
    assert_eq!(result.versions[3].repositories, ["high", "low"]);
    assert!(!result.versions[2].stable);
    assert_eq!(result.successful_repositories, ["high", "low"]);
    assert_eq!(result.errors[0].repository, "broken");
    assert_eq!(result.errors[0].error, NijikaError::Http { status: 404 });
    assert_eq!(transport.0.lock().unwrap().peak, 2);
}
#[tokio::test]
async fn transient_retries_are_bounded_and_permanent_errors_not_retried() {
    let transport = Scripted::default();
    transport.push("retry", Err(NijikaError::Timeout));
    transport.push(
        "retry",
        Ok(HttpResponse {
            status: 503,
            body: String::new(),
        }),
    );
    transport.push("retry", ok(XML));
    let mut resolver = Resolver::new(transport.clone());
    add(&mut resolver, "retry", 0);
    let result = resolver
        .get_versions(&coordinate(), Some("retry"))
        .await
        .unwrap();
    assert_eq!(result.versions[0].version, "1.0");
    assert_eq!(
        transport.0.lock().unwrap().delays,
        [Duration::from_millis(200), Duration::from_millis(400)]
    );
    transport.push("retry", Err(NijikaError::Network));
    transport.push("retry", Err(NijikaError::Network));
    transport.push("retry", Err(NijikaError::Network));
    let result = resolver.get_versions(&coordinate(), None).await.unwrap();
    assert!(result.successful_repositories.is_empty());
    assert_eq!(result.errors[0].error, NijikaError::Network);
    transport.push("retry", ok("<html>not metadata</html>"));
    let result = resolver.get_versions(&coordinate(), None).await.unwrap();
    assert!(matches!(result.errors[0].error, NijikaError::Xml { .. }));
    assert_eq!(transport.0.lock().unwrap().calls.values().sum::<usize>(), 7);
}
#[tokio::test]
async fn metadata_query_rejects_wrong_kind_and_conflicting_coordinates() {
    let transport = Scripted::default();
    let mut resolver = Resolver::new(transport.clone());
    let snapshot = "<metadata><groupId>org.example</groupId><artifactId>demo</artifactId><version>1-SNAPSHOT</version></metadata>";
    for (id, xml) in [
        (
            "ok",
            "<metadata><versioning><versions><version>1</version></versions></versioning></metadata>",
        ),
        (
            "wrong-group",
            "<metadata><groupId>org.other</groupId><versioning><versions><version>2</version></versions></versioning></metadata>",
        ),
        (
            "wrong-artifact",
            "<metadata><artifactId>other</artifactId><versioning><versions><version>2</version></versions></versioning></metadata>",
        ),
        ("wrong-kind", snapshot),
    ] {
        add(&mut resolver, id, 0);
        transport.push(id, ok(xml));
    }
    let result = resolver.get_versions(&coordinate(), None).await.unwrap();
    assert_eq!(result.successful_repositories, ["ok"]);
    assert_eq!(
        result
            .versions
            .iter()
            .map(|item| item.version.as_str())
            .collect::<Vec<_>>(),
        ["1"]
    );
    assert_eq!(
        result
            .errors
            .iter()
            .map(|item| item.repository.as_str())
            .collect::<Vec<_>>(),
        ["wrong-artifact", "wrong-group", "wrong-kind"]
    );
    assert!(
        result
            .errors
            .iter()
            .all(|item| matches!(item.error, NijikaError::Xml { .. }))
    );

    let coordinate =
        MavenCoordinate::new("org.example", "demo", Some("1-SNAPSHOT".into())).unwrap();
    let path = coordinate.metadata_path().unwrap();
    for xml in [XML, "<metadata><version>2-SNAPSHOT</version></metadata>"] {
        transport.push_path("ok", &path, ok(xml));
        assert!(matches!(
            resolver.get_metadata("ok", &coordinate).await,
            Err(NijikaError::Xml { .. })
        ));
    }
    transport.push_path("ok", &path, ok(snapshot));
    assert!(matches!(
        resolver.get_metadata("ok", &coordinate).await,
        Ok(nijika_core::MavenMetadata::Snapshot(_))
    ));
}

#[tokio::test]
async fn selected_disabled_missing_and_invalid_coordinates_never_fall_back() {
    let transport = Scripted::default();
    transport.push("selected", ok(XML));
    let mut resolver = Resolver::new(transport.clone());
    add(&mut resolver, "selected", 0);
    let mut disabled = MavenRepository::new("disabled", "https://example.org/disabled/").unwrap();
    disabled.enabled = false;
    resolver.add_repository(disabled).unwrap();
    let result = resolver
        .get_versions(&coordinate(), Some("selected"))
        .await
        .unwrap();
    assert_eq!(result.successful_repositories, ["selected"]);
    assert!(matches!(
        resolver.get_versions(&coordinate(), Some("disabled")).await,
        Err(NijikaError::RepositoryNotFound { .. })
    ));
    assert!(matches!(
        resolver.get_versions(&coordinate(), Some("absent")).await,
        Err(NijikaError::RepositoryNotFound { .. })
    ));
    let invalid_selector = resolver
        .get_versions(&coordinate(), Some("https://user:secret@example.org/"))
        .await
        .unwrap_err();
    assert!(matches!(
        invalid_selector,
        NijikaError::InvalidConfig { .. }
    ));
    assert!(!invalid_selector.to_string().contains("secret"));
    let mut unsafe_coordinate = coordinate();
    unsafe_coordinate.artifact_id = "../secrets".into();
    assert!(
        resolver
            .get_versions(&unsafe_coordinate, None)
            .await
            .is_err()
    );
    assert_eq!(transport.0.lock().unwrap().calls.values().sum::<usize>(), 1);
}
#[test]
fn repository_and_configuration_validation_preserve_boundaries() {
    for url in [
        "file:///tmp/repo",
        "https://user:password@example.org/",
        "https://example.org/?token=secret",
        "https://example.org/#secret",
    ] {
        assert!(MavenRepository::new("test", url).is_err());
    }
    let repository = MavenRepository::new("custom", "https://example.org/nested").unwrap();
    assert_eq!(
        repository.metadata_url(&coordinate()).unwrap(),
        "https://example.org/nested/org/example/demo/maven-metadata.xml"
    );
    let json = r#"{"repositories":[{"id":"custom","url":"https://example.org/"}],"dependencies":[{"id":"demo","group":"org.example","artifact":"demo","repository":"custom","strategy":"none"}]}"#;
    let config = NijikaConfig::from_json(json).unwrap();
    assert_eq!(config.dependency("demo").unwrap().artifact, "demo");
    assert!(
        NijikaConfig::from_json(
            &json.replace(r#""repository":"custom""#, r#""repository":"missing""#)
        )
        .is_err()
    );
    assert!(NijikaConfig::from_json(&json.replace("org.example", "../bad")).is_err());
    let mut duplicate = config.clone();
    duplicate.repositories.push(config.repositories[0].clone());
    assert!(duplicate.validate().is_err());
    assert!(
        QueryOptions {
            concurrency: 0,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
}

#[cfg(feature = "native-http")]
#[tokio::test]
async fn native_transport_handles_http_errors_retry_and_body_timeout() {
    use nijika_core::resolver::ReqwestTransport;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let retried = Arc::new(AtomicUsize::new(0));
    let count = retried.clone();
    let server = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let count = count.clone();
            tokio::spawn(async move {
                let mut buffer = [0; 4096];
                let length = socket.read(&mut buffer).await.unwrap();
                let request = String::from_utf8_lossy(&buffer[..length]);
                let slow = request.contains("/slow/");
                let status = if request.contains("/missing/") {
                    "404 Not Found"
                } else if !slow && count.fetch_add(1, Ordering::SeqCst) == 0 {
                    "503 Service Unavailable"
                } else {
                    "200 OK"
                };
                if slow || status != "200 OK" {
                    let response = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: 999\r\nConnection: close\r\n\r\n<metadata>"
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                    tokio::time::sleep(Duration::from_millis(750)).await;
                } else {
                    let response = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{XML}",
                        XML.len()
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                }
            });
        }
    });
    let mut resolver = Resolver::new(ReqwestTransport::new());
    resolver
        .set_options(QueryOptions {
            timeout_ms: 250,
            retries: 1,
            concurrency: 3,
        })
        .unwrap();
    for id in ["retry", "missing", "slow"] {
        resolver
            .add_repository(MavenRepository::new(id, format!("http://{address}/{id}/")).unwrap())
            .unwrap();
    }
    let result = resolver.get_versions(&coordinate(), None).await.unwrap();
    assert_eq!(result.successful_repositories, ["retry"]);
    assert!(
        result
            .errors
            .iter()
            .any(|e| e.repository == "missing" && e.error == NijikaError::Http { status: 404 })
    );
    assert!(
        result
            .errors
            .iter()
            .any(|e| e.repository == "slow" && e.error == NijikaError::Timeout)
    );
    assert_eq!(retried.load(Ordering::SeqCst), 2);
    server.abort();
}
