# Python (FastAPI) vs Blood

Head-to-head HTTP benchmark comparing [src/worldpop/hello.py](../src/worldpop/hello.py) (Python FastAPI + Hypercorn + `uvloop`) against [blood-worldpop](../blood-worldpop) (Blood `v0.0.23` release build).

## Environment & Setup

- **Blood (`v0.0.23`, release build):** `blood-worldpop/worldpop-server` on `127.0.0.1:8086`
  - 1 non-blocking poll reactor thread ([`http.BoundServer`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/http/README.md))
  - 8 OS worker threads (`http.WorkerPool` via [`std.tasks.PoolTasks`](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/concurrency.md))
  - Pooled synchronous `redis.Client` connections ([`pkg/pool`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pool/README.md) + [`pkg/redis`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/redis/README.md))
  - `GET /` handled inline on the reactor thread (`BodyPlan.Discard`); Redis routes offloaded to the worker pool (`BodyPlan.Worker {}`)
- **Python (FastAPI + Hypercorn):** `src/worldpop/hello.py` on `127.0.0.1:8085`
  - `hypercorn hello:app --bind 127.0.0.1:8085 --workers 2 --worker-class uvloop --log-level warning` (matching `config/hypercorn_config.toml`)
  - `redis.asyncio` connection pool (`max_connections=500`)
- **Redis:** Local Homebrew Redis on `127.0.0.1:6379` seeded via `ops/world-cities.ipynb` (`59` states, `5,436` cities in `state:CA`).
- **Isolation:** Servers were benchmarked sequentially (one running at a time) for `10s` per run using `oha`.

## Benchmark Commands

```sh
# 1. Pure HTTP + JSON (c=16, 10s)
oha --no-tui -z 10s -c 16 http://127.0.0.1:8086/
oha --no-tui -z 10s -c 16 http://127.0.0.1:8085/

# 2. HTTP + Redis (c=5, 10s)
oha --no-tui -z 10s -c 5 "http://127.0.0.1:8086/cities/random?num=5"
oha --no-tui -z 10s -c 5 "http://127.0.0.1:8085/cities/random?num=5"

# 3. HTTP + Redis (c=16, 10s)
oha --no-tui -z 10s -c 16 "http://127.0.0.1:8086/cities/random?num=5"
oha --no-tui -z 10s -c 16 "http://127.0.0.1:8085/cities/random?num=5"
```

---

## Results

### 1. Pure HTTP + JSON (`GET /`, `c=16`)

> [!NOTE]
> **Disregard `GET /` for real-world comparisons:** this route does **not** hit Redis — it is essentially a simple JSON echo over HTTP that only measures raw server loop and JSON serialization overhead. Use tests 2 and 3 (`GET /cities/random?num=5`) below for the actual Redis-backed workload comparison.

| Metric | Blood (`worldpop-server`) | FastAPI (Hypercorn + uvloop) | Speedup |
|---|---:|---:|---:|
| **Success Rate** | 100.00% | 100.00% | — |
| **Requests/sec** | **186,994.52** | 8,605.07 | **21.7×** faster |
| **Total 200s (10s)** | 1,869,989 | 86,041 | +1,783,948 |
| **Average** | **0.1 ms** | 1.9 ms | **19.0×** faster |
| **p50 (Median)** | **0.1 ms** | 1.8 ms | **18.0×** faster |
| **p90** | **0.1 ms** | 2.6 ms | **26.0×** faster |
| **p95** | **0.1 ms** | 2.8 ms | **28.0×** faster |
| **p99** | **0.2 ms** | 3.1 ms | **15.5×** faster |
| **Fastest / Slowest** | 0.0 ms / 1.0 ms | 0.7 ms / 11.5 ms | — |

### 2. HTTP + Redis (`GET /cities/random?num=5`, `c=5`)

| Metric | Blood (`worldpop-server`) | FastAPI (Hypercorn + uvloop) | Speedup |
|---|---:|---:|---:|
| **Success Rate** | 100.00% | 100.00% | — |
| **Requests/sec** | **35,865.66** | 5,949.86 | **6.0×** faster |
| **Total 200s (10s)** | 358,660 | 59,495 | +299,165 |
| **Average** | **0.1 ms** | 0.8 ms | **8.0×** faster |
| **p50 (Median)** | **0.1 ms** | 0.9 ms | **9.0×** faster |
| **p90** | **0.2 ms** | 1.2 ms | **6.0×** faster |
| **p95** | **0.2 ms** | 1.4 ms | **7.0×** faster |
| **p99** | **0.2 ms** | 1.4 ms | **7.0×** faster |
| **Fastest / Slowest** | 0.1 ms / 0.8 ms | 0.4 ms / 10.8 ms | — |

### 3. HTTP + Redis (`GET /cities/random?num=5`, `c=16`)

| Metric | Blood (`worldpop-server`) | FastAPI (Hypercorn + uvloop) | Speedup |
|---|---:|---:|---:|
| **Success Rate** | 100.00% | 100.00% | — |
| **Requests/sec** | **49,974.73** | 6,658.39 | **7.5×** faster |
| **Total 200s (10s)** | 499,744 | 66,574 | +433,170 |
| **Average** | **0.3 ms** | 2.4 ms | **8.0×** faster |
| **p50 (Median)** | **0.3 ms** | 2.4 ms | **8.0×** faster |
| **p90** | **0.4 ms** | 3.0 ms | **7.5×** faster |
| **p95** | **0.4 ms** | 3.4 ms | **8.5×** faster |
| **p99** | **0.4 ms** | 3.7 ms | **9.3×** faster |
| **Fastest / Slowest** | 0.2 ms / 1.0 ms | 0.8 ms / 6.2 ms | — |

## Takeaways

- **Pure HTTP (`GET /`):** Disregard this for real workload comparisons — it makes zero Redis calls (just a static JSON echo), so it only isolates Blood's native compiled poll reactor + compile-time `@derive(std.Json)` serialization (~187k req/s, `0.2 ms` p99) against Python's ASGI + Pydantic + Prometheus middleware stack (8.6k req/s).
- **Redis-backed (`/cities/random?num=5`):** Even with two sequential `SRANDMEMBER` round-trips per request, Blood scales from **35.9k req/s (`c=5`)** to **50.0k req/s (`c=16`)** across its 8-worker OS thread pool and `pkg/pool` connection reuse, keeping **p99 at 0.4 ms** (7.5× FastAPI's 6.7k req/s and 3.7 ms p99).

## References

- [Blood Concurrency & `std.tasks.PoolTasks`](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/concurrency.md)
- [Blood `pkg/pool` (`Pool<T>`)](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pool/README.md) ([`pool.blood`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pool/pool.blood))
- [Blood `pkg/http` (`BoundServer` & `WorkerPool`)](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/http/README.md)
- [Blood `pkg/redis`](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/redis/README.md)
- [Upstream `WorkerPool` scaling issue (`#2941`)](https://github.com/anomalyco/blood/issues/2941)
