class R {
    var a = db.Orders.FromSql($"SELECT * FROM orders WHERE id = {id}");
    var b = db.Orders.FromSql($"SELECT {cols} FROM orders");
    var c = db.Orders.FromSql($"SELECT * FROM orders ORDER BY {col}");
    var d = db.Orders.FromSql($"INSERT INTO orders (a, b) VALUES ({x}, {y})");
}
