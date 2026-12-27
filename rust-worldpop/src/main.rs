use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use redis::{aio::ConnectionManager, AsyncCommands};
use serde::{Deserialize, Serialize};
use std::{
    env,
    net::SocketAddr,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
struct AppState {
    redis: ConnectionManager,
}

#[derive(Debug, Deserialize)]
struct NumQuery {
    num: Option<String>,
}

impl NumQuery {
    fn count(&self) -> usize {
        self.num
            .as_deref()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(1)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct RootReply {
    greeting: &'static str,
    msg: &'static str,
    time_str: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct RandomCityResponse {
    random_city: Vec<String>,
    time_taken: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct RandomCityRandomStateResponse {
    random_cities: Vec<String>,
    random_state: String,
    time_taken: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct RandomStateResponse {
    random_state: Vec<String>,
    time_taken: String,
}

fn format_ms(elapsed_ns: u128) -> String {
    let hundredths = (elapsed_ns + 5_000) / 10_000;
    let whole = hundredths / 100;
    let frac = hundredths % 100;
    format!("{whole}.{frac:02}ms")
}

async fn root() -> Json<RootReply> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Json(RootReply {
        greeting: "Hello,there",
        msg: "Welcome to the Random City Generator",
        time_str: secs.to_string(),
    })
}

async fn random_city_by_state(
    State(mut state): State<AppState>,
    Path(region): Path<String>,
    Query(query): Query<NumQuery>,
) -> impl IntoResponse {
    let start = Instant::now();
    let num = query.count();
    let key = format!("state:{}", region.trim().to_ascii_uppercase());

    match state
        .redis
        .srandmember_multiple::<_, Vec<String>>(key, num)
        .await
    {
        Ok(random_city) => (
            StatusCode::OK,
            Json(RandomCityResponse {
                random_city,
                time_taken: format_ms(start.elapsed().as_nanos()),
            }),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("redis error: {err}\n"),
        )
            .into_response(),
    }
}

async fn random_city(
    State(mut state): State<AppState>,
    Query(query): Query<NumQuery>,
) -> impl IntoResponse {
    let start = Instant::now();
    let num = query.count();

    let states: Vec<String> = match state
        .redis
        .srandmember_multiple::<_, Vec<String>>("states", num)
        .await
    {
        Ok(v) => v,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("redis error: {err}\n"),
            )
                .into_response();
        }
    };

    if states.is_empty() {
        return (
            StatusCode::OK,
            Json(RandomCityRandomStateResponse {
                random_cities: Vec::new(),
                random_state: String::new(),
                time_taken: format_ms(start.elapsed().as_nanos()),
            }),
        )
            .into_response();
    }

    let chosen = states[fastrand::usize(..states.len())].clone();
    let key = format!("state:{}", chosen.to_ascii_uppercase());

    match state
        .redis
        .srandmember_multiple::<_, Vec<String>>(key, num)
        .await
    {
        Ok(random_cities) => (
            StatusCode::OK,
            Json(RandomCityRandomStateResponse {
                random_cities,
                random_state: chosen,
                time_taken: format_ms(start.elapsed().as_nanos()),
            }),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("redis error: {err}\n"),
        )
            .into_response(),
    }
}

async fn random_state(
    State(mut state): State<AppState>,
    Query(query): Query<NumQuery>,
) -> impl IntoResponse {
    let start = Instant::now();
    let num = query.count();

    match state
        .redis
        .srandmember_multiple::<_, Vec<String>>("states", num)
        .await
    {
        Ok(random_state) => (
            StatusCode::OK,
            Json(RandomStateResponse {
                random_state,
                time_taken: format_ms(start.elapsed().as_nanos()),
            }),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("redis error: {err}\n"),
        )
            .into_response(),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[tokio::main]
async fn main() {
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8087);
    let redis_url =
        env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379/0".to_string());

    let client = redis::Client::open(redis_url).expect("invalid REDIS_URL");
    let manager = ConnectionManager::new(client)
        .await
        .expect("failed to connect to Redis");

    let app = Router::new()
        .route("/", get(root))
        .route("/state/{state}/random_city", get(random_city_by_state))
        .route("/cities/random", get(random_city))
        .route("/states/random", get(random_state))
        .with_state(AppState { redis: manager });

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    eprintln!("rust-worldpop listening on http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_ms_hundredths() {
        assert_eq!(format_ms(0), "0.00ms");
        assert_eq!(format_ms(50_000), "0.05ms");
        assert_eq!(format_ms(1_234_000), "1.23ms");
    }

    #[test]
    fn parses_num_query_with_fallback() {
        assert_eq!(NumQuery { num: None }.count(), 1);
        assert_eq!(
            NumQuery {
                num: Some("5".to_string())
            }
            .count(),
            5
        );
        assert_eq!(
            NumQuery {
                num: Some("0".to_string())
            }
            .count(),
            1
        );
        assert_eq!(
            NumQuery {
                num: Some("abc".to_string())
            }
            .count(),
            1
        );
    }

    #[test]
    fn serializes_root_reply() {
        let reply = RootReply {
            greeting: "Hello,there",
            msg: "Welcome to the Random City Generator",
            time_str: "123".to_string(),
        };
        let json = serde_json::to_string(&reply).expect("json encode");
        assert!(json.contains(r#""greeting":"Hello,there""#));
        assert!(json.contains(r#""time_str":"123""#));
    }
}
