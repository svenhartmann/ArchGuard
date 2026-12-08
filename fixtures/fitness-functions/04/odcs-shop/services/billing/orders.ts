export function saveOrder(db: any) {
  return db.query("INSERT INTO orders (id) VALUES (1)");
}
