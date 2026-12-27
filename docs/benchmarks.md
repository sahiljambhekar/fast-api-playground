# Python (FastAPI) vs Rust (`axum` + `tokio`) vs Blood vs Go

Head-to-head Redis-backed HTTP benchmark comparing four distinct concurrency models on the exact same `worldpop` workload:
- **Rust (`axum` + `tokio`, `--release`):** [rust-worldpop](../rust-worldpop) — compiled stackless `async`/`await`
- **Blood (`v0.0.23`, release build):** [blood-worldpop](../blood-worldpop) — compiled poll reactor + OS thread pool (zero GC)
- **Go (`net/http` + `go-redis/v9`):** [go-worldpop](../go-worldpop) — compiled M:N green threads (goroutines + GC)
- **Python (FastAPI + Hypercorn):** [src/worldpop/hello.py](../src/worldpop/hello.py) — interpreted `asyncio` event loop (`uvloop`)

All runs hit `GET /cities/random?num=5`, which performs two sequential Redis `SRANDMEMBER` round-trips per request (`SRANDMEMBER states 5`, pick a state, then `SRANDMEMBER state:<STATE> 5`).

## Environment & Setup

- **Rust (`rustc 1.94.1`, `--release`):** `rust-worldpop/target/release/rust-worldpop` on `127.0.0.1:8087`
  - `axum 0.8` + `tokio` multi-threaded async runtime
  - `redis::aio::ConnectionManager` (async multiplexed connection)
  - `serde_json` for JSON serialization
- **Blood (`v0.0.23`, release build):** `blood-worldpop/worldpop-server` on `127.0.0.1:8086`
  - 1 non-blocking poll reactor thread ([`http.BoundServer`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/http/README.md))
  - 8 OS worker threads (`http.WorkerPool` via [`std.tasks.PoolTasks`](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/concurrency.md))
  - Pooled synchronous `redis.Client` connections ([`pkg/pool`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pool/README.md) + [`pkg/redis`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/redis/README.md))
  - Redis routes offloaded to the worker pool (`BodyPlan.Worker {}`)
- **Go (`go 1.26.0`):** `go-worldpop/go-worldpop` on `127.0.0.1:8088`
  - Standard library `net/http` (`http.NewServeMux`) + `encoding/json`
  - `github.com/redis/go-redis/v9` (`PoolSize: 64`)
- **Python (FastAPI + Hypercorn):** `src/worldpop/hello.py` on `127.0.0.1:8085`
  - `hypercorn hello:app --bind 127.0.0.1:8085 --workers 2 --worker-class uvloop --log-level warning` (matching `config/hypercorn_config.toml`)
  - `redis.asyncio` connection pool (`max_connections=500`)
- **Redis:** Local Homebrew Redis on `127.0.0.1:6379` seeded via `ops/world-cities.ipynb` (`59` states, `5,436` cities in `state:CA`).
- **Isolation:** Servers were benchmarked sequentially (one running at a time) for `10s` per run using `oha`.

## Benchmark Commands

```sh
# 1. Low Concurrency (c=5, 10s)
oha --no-tui -z 10s -c 5 "http://127.0.0.1:8087/cities/random?num=5"
oha --no-tui -z 10s -c 5 "http://127.0.0.1:8086/cities/random?num=5"
oha --no-tui -z 10s -c 5 "http://127.0.0.1:8088/cities/random?num=5"
oha --no-tui -z 10s -c 5 "http://127.0.0.1:8085/cities/random?num=5"

# 2. Medium Concurrency (c=16, 10s)
oha --no-tui -z 10s -c 16 "http://127.0.0.1:8087/cities/random?num=5"
oha --no-tui -z 10s -c 16 "http://127.0.0.1:8086/cities/random?num=5"
oha --no-tui -z 10s -c 16 "http://127.0.0.1:8088/cities/random?num=5"
oha --no-tui -z 10s -c 16 "http://127.0.0.1:8085/cities/random?num=5"

# 3. High Concurrency (c=64, 10s)
oha --no-tui -z 10s -c 64 "http://127.0.0.1:8087/cities/random?num=5"
oha --no-tui -z 10s -c 64 "http://127.0.0.1:8086/cities/random?num=5"
oha --no-tui -z 10s -c 64 "http://127.0.0.1:8088/cities/random?num=5"
oha --no-tui -z 10s -c 64 "http://127.0.0.1:8085/cities/random?num=5"
```

---

## Results

### Summary (`GET /cities/random?num=5`)

| Concurrency | Rust (`axum` + `tokio`) | Blood (`worldpop-server`) | Go (`net/http` + `go-redis`) | FastAPI (Hypercorn + `uvloop`) |
|---|---:|---:|---:|---:|
| **`c=5`** | **46.7k** req/s (`0.2 ms` p99) | **35.9k** req/s (`0.2 ms` p99) | 32.5k req/s (`0.3 ms` p99) | 5.9k req/s (`1.4 ms` p99) |
| **`c=16`** | **79.1k** req/s (`0.3 ms` p99) | **50.0k** req/s (`0.4 ms` p99) | 37.3k req/s (`0.6 ms` p99) | 6.7k req/s (`3.7 ms` p99) |
| **`c=64`** | **110.9k** req/s (`0.8 ms` p99) | **47.5k** req/s (`2.6 ms` p99) | 42.9k req/s (`1.9 ms` p99) | 5.9k req/s (`28.1 ms` p99) |

### 1. Low Concurrency (`c=5`, `10s`)

| Metric | Rust (`axum` + `tokio`) | Blood (`worldpop-server`) | Go (`net/http` + `go-redis`) | FastAPI (Hypercorn + `uvloop`) |
|---|---:|---:|---:|---:|
| **Success Rate** | 100.00% | 100.00% | 100.00% | 100.00% |
| **Requests/sec** | **46,743.71** | 35,865.66 | 32,460.43 | 5,949.86 |
| **Total 200s (10s)** | 467,451 | 358,660 | 324,642 | 59,495 |
| **Average** | **0.1 ms** | **0.1 ms** | 0.2 ms | 0.8 ms |
| **p50 (Median)** | **0.1 ms** | **0.1 ms** | **0.1 ms** | 0.9 ms |
| **p90** | **0.1 ms** | 0.2 ms | 0.2 ms | 1.2 ms |
| **p95** | **0.1 ms** | 0.2 ms | 0.2 ms | 1.4 ms |
| **p99** | **0.2 ms** | **0.2 ms** | 0.3 ms | 1.4 ms |
| **Fastest / Slowest** | 0.0 ms / 1.0 ms | 0.1 ms / 0.8 ms | 0.1 ms / 2.2 ms | 0.4 ms / 10.8 ms |

### 2. Medium Concurrency (`c=16`, `10s`)

| Metric | Rust (`axum` + `tokio`) | Blood (`worldpop-server`) | Go (`net/http` + `go-redis`) | FastAPI (Hypercorn + `uvloop`) |
|---|---:|---:|---:|---:|
| **Success Rate** | 100.00% | 100.00% | 100.00% | 100.00% |
| **Requests/sec** | **79,082.87** | 49,974.73 | 37,308.49 | 6,658.39 |
| **Total 200s (10s)** | 790,865 | 499,744 | 373,104 | 66,574 |
| **Average** | **0.2 ms** | 0.3 ms | 0.4 ms | 2.4 ms |
| **p50 (Median)** | **0.2 ms** | 0.3 ms | 0.4 ms | 2.4 ms |
| **p90** | **0.2 ms** | 0.4 ms | 0.5 ms | 3.0 ms |
| **p95** | **0.3 ms** | 0.4 ms | 0.6 ms | 3.4 ms |
| **p99** | **0.3 ms** | 0.4 ms | 0.6 ms | 3.7 ms |
| **Fastest / Slowest** | 0.1 ms / 2.3 ms | 0.2 ms / 1.0 ms | 0.1 ms / 2.0 ms | 0.8 ms / 6.2 ms |

### 3. High Concurrency (`c=64`, `10s`)

| Metric | Rust (`axum` + `tokio`) | Blood (`worldpop-server`) | Go (`net/http` + `go-redis`) | FastAPI (Hypercorn + `uvloop`) |
|---|---:|---:|---:|---:|
| **Success Rate** | 100.00% | 100.00% | 100.00% | 100.00% |
| **Requests/sec** | **110,938.10** | 47,481.39 | 42,892.97 | 5,899.82 |
| **Total 200s (10s)** | 1,109,494 | 474,833 | 428,963 | 58,946 |
| **Average** | **0.6 ms** | 1.3 ms | 1.5 ms | 10.8 ms |
| **p50 (Median)** | **0.6 ms** | 1.3 ms | 1.5 ms | 9.9 ms |
| **p90** | **0.7 ms** | 1.5 ms | 1.7 ms | 12.4 ms |
| **p95** | **0.7 ms** | 1.8 ms | 1.8 ms | 15.0 ms |
| **p99** | **0.8 ms** | 2.6 ms | 1.9 ms | 28.1 ms |
| **Fastest / Slowest** | 0.1 ms / 10.8 ms | 1.0 ms / 14.2 ms | 0.6 ms / 5.7 ms | 9.4 ms / 46.0 ms |

## Four Concurrency Models & Takeaways

1. **Rust (`tokio`) — compiled stackless `async`/`await`:** Multiplexes all 64 concurrent requests asynchronously onto Redis without thread-pool queuing, scaling cleanly from `46.7k` (`c=5`) → `79.1k` (`c=16`) → **`110.9k` req/s at `0.8 ms` p99**.
2. **Blood (`PoolTasks` + poll reactor) — zero-GC native + OS worker pool:** Beats Go on throughput at every concurrency level (`35.9k` / `50.0k` / `47.5k` vs Go's `32.5k` / `37.3k` / `42.9k`) thanks to zero GC and compile-time `@derive(std.Json)`. Because `pkg/redis` is synchronous and `blood-worldpop` uses `WORKERS=8`, throughput plateaus around ~`47k–50k` req/s once concurrency exceeds 8 workers and tail latency rises at `c=64` (`2.6 ms` p99).
3. **Go (goroutines) — compiled M:N green threads + GC:** Scales smoothly with concurrency (`32.5k` → `37.3k` → `42.9k`) and holds a tighter `c=64` p99 than Blood's 8-worker queue (`1.9 ms` vs `2.6 ms`), while paying a small GC + `net/http` + `encoding/json` reflection tax on peak throughput.
4. **Python (`uvloop`) — interpreted `asyncio` event loop:** Clean and ergonomic, but ~`7×–18×` behind the compiled native stacks (`5.9k–6.7k` req/s).

## Why not Zig?

Zig `0.14` still has no async I/O (`async` was removed in `0.11` and is still being redesigned), so a Zig HTTP + Redis server (`httpz` + blocking Redis) ends up using the **exact same poll-reactor + OS worker-pool + connection-pool architecture as Blood**, just with manual allocators and more boilerplate. Go, by contrast, completes the four classic concurrency models side-by-side (`uvloop`, `tokio`, `PoolTasks`, and M:N goroutines).

## References

- [Blood Concurrency & `std.tasks.PoolTasks`](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/concurrency.md)
- [Blood `pkg/pool` (`Pool<T>`)](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pool/README.md) ([`pool.blood`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pool/pool.blood))
- [Blood `pkg/http` (`BoundServer` & `WorkerPool`)](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/http/README.md)
- [Blood `pkg/redis`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/redis/README.md)
- [Upstream `WorkerPool` scaling issue (`#2941`)](https://github.com/anomalyco/blood/issues/2941)
