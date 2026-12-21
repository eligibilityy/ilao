use std::time::Duration;

use crate::packages::Download;

pub const GIVE_UP_AFTER: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl HttpRequest {
    pub fn get(url: &str) -> Self {
        Self { method: "GET".into(), url: url.into(), headers: vec![], body: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub trait Network: Send + Sync {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, String>;
}

pub struct Offline;

impl Network for Offline {
    fn send(&self, _request: &HttpRequest) -> Result<HttpResponse, String> {
        Err("there is no network".into())
    }
}

pub struct Web(ureq::Agent);

impl Default for Web {
    fn default() -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(GIVE_UP_AFTER))
            .http_status_as_error(false)
            .user_agent("ilao")
            .build();
        Self(config.into())
    }
}

impl Download for Web {
    fn download(&self, address: &str, most: u64) -> Result<Vec<u8>, String> {
        let mut response = self.0.get(address).call().map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        if status != 200 {
            return Err(format!("{address} answered {status}"));
        }
        response.body_mut().with_config().limit(most + 1).read_to_vec().map_err(|e| e.to_string())
    }
}

impl Network for Web {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, String> {
        let mut builder = ureq::http::Request::builder().method(request.method.as_str()).uri(&request.url);
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        let built = builder.body(request.body.clone().unwrap_or_default()).map_err(|e| e.to_string())?;
        let mut response = self.0.run(built).map_err(|e| match e {
            ureq::Error::Timeout(_) => format!("it took longer than {} s", GIVE_UP_AFTER.as_secs()),
            e => e.to_string(),
        })?;
        let status = response.status().as_u16();
        let body = response.body_mut().read_to_string().map_err(|e| e.to_string())?;
        Ok(HttpResponse { status, body })
    }
}
