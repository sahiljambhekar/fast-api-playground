package main

import (
	"context"
	"encoding/json"
	"fmt"
	"log"
	"math/rand/v2"
	"net/http"
	"os"
	"os/signal"
	"strconv"
	"strings"
	"syscall"
	"time"

	"github.com/redis/go-redis/v9"
)

type RootReply struct {
	Greeting string `json:"greeting"`
	Msg      string `json:"msg"`
	TimeStr  string `json:"time_str"`
}

type RandomCityResponse struct {
	RandomCity []string `json:"random_city"`
	TimeTaken  string   `json:"time_taken"`
}

type RandomCityRandomStateResponse struct {
	RandomCities []string `json:"random_cities"`
	RandomState  string   `json:"random_state"`
	TimeTaken    string   `json:"time_taken"`
}

type RandomStateResponse struct {
	RandomState []string `json:"random_state"`
	TimeTaken   string   `json:"time_taken"`
}

func formatMs(d time.Duration) string {
	hundredths := (d.Nanoseconds() + 5_000) / 10_000
	whole := hundredths / 100
	frac := hundredths % 100
	return fmt.Sprintf("%d.%02dms", whole, frac)
}

func parseNum(raw string) int64 {
	if raw == "" {
		return 1
	}
	n, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || n <= 0 {
		return 1
	}
	return n
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func main() {
	port := os.Getenv("PORT")
	if port == "" {
		port = "8088"
	}
	redisURL := os.Getenv("REDIS_URL")
	if redisURL == "" {
		redisURL = "redis://127.0.0.1:6379/0"
	}

	opts, err := redis.ParseURL(redisURL)
	if err != nil {
		log.Fatalf("invalid REDIS_URL: %v", err)
	}
	opts.PoolSize = 64
	rdb := redis.NewClient(opts)
	defer rdb.Close()

	if err := rdb.Ping(context.Background()).Err(); err != nil {
		log.Fatalf("failed to connect to Redis: %v", err)
	}

	mux := http.NewServeMux()
	mux.HandleFunc("GET /", func(w http.ResponseWriter, _ *http.Request) {
		writeJSON(w, http.StatusOK, RootReply{
			Greeting: "Hello,there",
			Msg:      "Welcome to the Random City Generator",
			TimeStr:  strconv.FormatInt(time.Now().Unix(), 10),
		})
	})

	mux.HandleFunc("GET /state/{state}/random_city", func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		state := strings.ToUpper(strings.TrimSpace(r.PathValue("state")))
		num := parseNum(r.URL.Query().Get("num"))

		cities, err := rdb.SRandMemberN(r.Context(), "state:"+state, num).Result()
		if err != nil {
			http.Error(w, fmt.Sprintf("redis error: %v", err), http.StatusInternalServerError)
			return
		}
		writeJSON(w, http.StatusOK, RandomCityResponse{
			RandomCity: cities,
			TimeTaken:  formatMs(time.Since(start)),
		})
	})

	mux.HandleFunc("GET /cities/random", func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		num := parseNum(r.URL.Query().Get("num"))

		states, err := rdb.SRandMemberN(r.Context(), "states", num).Result()
		if err != nil {
			http.Error(w, fmt.Sprintf("redis error: %v", err), http.StatusInternalServerError)
			return
		}
		if len(states) == 0 {
			writeJSON(w, http.StatusOK, RandomCityRandomStateResponse{
				RandomCities: []string{},
				RandomState:  "",
				TimeTaken:    formatMs(time.Since(start)),
			})
			return
		}

		chosen := states[rand.IntN(len(states))]
		cities, err := rdb.SRandMemberN(r.Context(), "state:"+strings.ToUpper(chosen), num).Result()
		if err != nil {
			http.Error(w, fmt.Sprintf("redis error: %v", err), http.StatusInternalServerError)
			return
		}
		writeJSON(w, http.StatusOK, RandomCityRandomStateResponse{
			RandomCities: cities,
			RandomState:  chosen,
			TimeTaken:    formatMs(time.Since(start)),
		})
	})

	mux.HandleFunc("GET /states/random", func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		num := parseNum(r.URL.Query().Get("num"))

		states, err := rdb.SRandMemberN(r.Context(), "states", num).Result()
		if err != nil {
			http.Error(w, fmt.Sprintf("redis error: %v", err), http.StatusInternalServerError)
			return
		}
		writeJSON(w, http.StatusOK, RandomStateResponse{
			RandomState: states,
			TimeTaken:   formatMs(time.Since(start)),
		})
	})

	addr := "127.0.0.1:" + port
	srv := &http.Server{
		Addr:    addr,
		Handler: mux,
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	go func() {
		<-ctx.Done()
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_ = srv.Shutdown(shutdownCtx)
	}()

	log.Printf("go-worldpop listening on http://%s", addr)
	if err := srv.ListenAndServe(); err != nil && err != http.ErrServerClosed {
		log.Fatalf("server error: %v", err)
	}
}
