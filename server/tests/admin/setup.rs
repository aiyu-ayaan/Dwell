use dwell_server::{admin::{self, Admin}, clickhouse::ClickHouse, migrate, secret::Key, settings};
use reqwest::{Method, Response};
use serde_json::{Value, json};
use sqlx::PgPool;

pub const URL: &str = "https://dwell.test";
pub const PASSWORD: &str = "correct horse battery";

pub const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

pub struct Server { pub pg: PgPool, pub address: String, name: String }

impl Server {
    pub async fn start() -> Self {
        let name = format!("test_{}", uuid::Uuid::new_v4().simple());
        let main = PgPool::connect(&settings::database_url()).await.expect("start docker-compose.local.db.yml first");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}"))).execute(&main).await.unwrap();
        let (server, _) = { let url = settings::database_url(); let (server, db) = url.rsplit_once('/').unwrap(); (server.to_owned(), db.to_owned()) };
        let pg = PgPool::connect(&format!("{server}/{name}")).await.unwrap();
        migrate::run(&pg, &ClickHouse::from_env()).await.unwrap();
        Self { address: Self::listen(&pg).await, pg, name }
    }

    async fn listen(pg: &PgPool) -> String {
        let admin = Admin::new(pg.clone(), Key::new(KEY).unwrap(), URL).unwrap().reaching(vec!["127.0.0.0/8".parse().unwrap()]).unwrap();
        let files = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/admin/files");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, admin::router(admin, files)).await });
        address
    }

    /// Another copy of the service on the same databases.
    pub async fn copy(&self) -> Self { Self { address: Self::listen(&self.pg).await, pg: self.pg.clone(), name: self.name.clone() } }

    pub async fn stop(self) {
        self.pg.close().await;
        let main = PgPool::connect(&settings::database_url()).await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP DATABASE {} WITH (FORCE)", self.name))).execute(&main).await.unwrap();
    }

    pub fn browser(&self) -> Browser { Browser { address: self.address.clone(), cookies: vec![], origin: Some(URL.into()) } }

    /// The first owner, through the command line.
    pub async fn owner(&self) -> Browser {
        let link = admin::invite_owner(&self.pg, URL, &format!("owner-{}@x.example", uuid::Uuid::new_v4())).await.unwrap();
        self.join(&link).await
    }

    pub async fn join(&self, link: &str) -> Browser {
        let mut b = self.browser();
        assert_eq!(b.send(Method::POST, "/api/invites/accept", json!({ "token": token(link), "name": "N", "password": PASSWORD })).await.status(), 204);
        b
    }

    pub async fn member(&self, owner: &mut Browser, access: Value) -> Browser {
        let mut form = json!({ "email": format!("{}@x.example", uuid::Uuid::new_v4()) });
        form.as_object_mut().unwrap().extend(access.as_object().unwrap().clone());
        let made = owner.json(Method::POST, "/api/team/invites", form).await;
        self.join(made["link"].as_str().unwrap()).await
    }
}

pub fn token(link: &str) -> &str { link.strip_prefix("https://dwell.test/invite#").unwrap() }

#[derive(Clone)]
pub struct Browser { address: String, pub cookies: Vec<(String, String)>, pub origin: Option<String> }

impl Browser {
    pub async fn send(&mut self, method: Method, path: &str, body: Value) -> Response {
        let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
        let mut request = http.request(method.clone(), format!("{}{path}", self.address)).header("cookie", self.cookies.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; "));
        if let Some(origin) = &self.origin { request = request.header("origin", origin) }
        if method != Method::GET { request = request.json(&body) }
        let response = request.send().await.unwrap();
        for set in response.headers().get_all("set-cookie") {
            let set = set.to_str().unwrap();
            for rule in ["; Secure", "; HttpOnly", "; SameSite=Lax", "; Path=/"] { assert!(set.contains(rule), "{set}"); }
            let (name, value) = set.split(';').next().unwrap().split_once('=').unwrap();
            self.cookies.retain(|(n, _)| n != name);
            if !value.is_empty() { self.cookies.push((name.into(), value.into())) }
        }
        response
    }
    pub async fn status(&mut self, method: Method, path: &str, body: Value) -> u16 { self.send(method, path, body).await.status().as_u16() }
    pub async fn json(&mut self, method: Method, path: &str, body: Value) -> Value {
        let response = self.send(method, path, body).await;
        assert!(response.status().is_success(), "{path}: {}", response.status());
        response.json().await.unwrap()
    }
    pub async fn get(&mut self, path: &str) -> Value { self.json(Method::GET, path, Value::Null).await }
    pub async fn id(&mut self) -> i64 { self.get("/api/me").await["member"]["id"].as_i64().unwrap() }
}
