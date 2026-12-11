package sharedclient

import (
	"net/http"
	"google.golang.org/grpc"
)

func FetchOrder(client *http.Client) {
	req, _ := http.NewRequest("GET", "http://orders:8080/orders", nil)
	client.Do(req)
}

func FetchOrderGrpc() {
	conn, _ := grpc.NewClient("orders:5000")
	client := pb.NewOrdersClient(conn)
	client.GetOrder(ctx, req)
}
