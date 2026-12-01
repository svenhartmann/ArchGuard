class R {
    var a = db.Orders.FromSql($"SELECT * FROM orders_{suffix}");
    var b = db.Orders.FromSql($"SELECT * FROM {schema}.orders");
}
