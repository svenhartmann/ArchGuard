builder.Services.AddGrpcClient<OrdersGrpcClient>(o => o.Address = new("http://orders"));
