class R {
    var a = db.Items.FromSql($"SELECT {cols} FROM items");
    var b = db.Lines.FromSql($"SELECT * FROM lines ORDER BY {col}");
    var c = db.Carts.FromSql($"SELECT * FROM carts WHERE id IN ({ids})");
    var d = db.Database.ExecuteSqlInterpolated($"INSERT INTO payments VALUES ({a}, {b})");
}
