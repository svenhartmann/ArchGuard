class R {
    var r = db.Orders.FromSql($"SELECT * FROM {table} WHERE id = 1");
}
