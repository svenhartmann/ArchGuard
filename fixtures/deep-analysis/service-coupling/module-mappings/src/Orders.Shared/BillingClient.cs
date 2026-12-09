builder.Services.AddHttpClient<BillingClient>(o => o.BaseAddress = new("http://billing"));
