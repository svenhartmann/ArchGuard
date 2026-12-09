package main

import (
	"net/http"
	"os"
	"google.golang.org/grpc"
)

func callSelfHttp(client *http.Client) {
	req, _ := http.NewRequest("GET", "http://orders:8080/internal/reprice", nil)
	client.Do(req)
	// http.NewRequest("GET", "http://orders:8080/commented", nil)
	doc := "http://orders:8080/not-a-call"
	_ = doc
}

func callSelfGrpc() {
	addr := os.Getenv("ORDERS_RPC_ADDR")
	conn, _ := grpc.NewClient(addr)
	client := pb.NewOrdersClient(conn)
	client.Sync(ctx, req)
}

func callBilling(client *http.Client) {
	url := os.Getenv("BILLING_URL")
	req, _ := http.NewRequest("POST", url+"/charge", nil)
	client.Do(req)
}
