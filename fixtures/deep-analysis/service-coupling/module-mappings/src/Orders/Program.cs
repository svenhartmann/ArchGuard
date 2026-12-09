builder.Services.AddHttpClient<SelfClient>(o => o.BaseAddress = new("http://orders"));
