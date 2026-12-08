export function readOrders(db: any) {
  return db.query("SELECT id FROM orders");
}
